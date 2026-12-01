//! The window: a title bar, a panel of sections, the selected section, and a
//! status bar, in the light or dark theme of Windows (RF-10.1 to RF-10.7,
//! AD-46 to AD-48).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use flagscope_core::{Build, Feature, FeatureId, FeatureState};
use flagscope_scanner::{SavedList, ScanOptions};
use flagscope_store::{Action, Operation};
use gpui::{
    AnyElement, Context, Corner, Div, ElementId, Entity, FocusHandle, Focusable, FontWeight,
    KeyDownEvent, KeyUpEvent, ScrollStrategy, SharedString, Stateful, UniformListScrollHandle,
    Window, WindowControlArea, anchored, deferred, div, prelude::*, px, uniform_list,
};

use crate::i18n::{grouped, t, tn};
use crate::text_input::TextInput;
use crate::theme::{self, Theme};
use crate::{FocusNext, FocusPrevious};

/// Height of one feature row, fixed for the virtualized list.
const ROW_HEIGHT: f32 = 28.;
/// Components named in the status bar before "and N more" (RF-10.8).
const STATUS_COMPONENTS: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Features,
    Changed,
}

/// The feature list of the installed build, as far as it could be read.
enum ListLoad {
    Loaded(SavedList),
    Missing(Build),
    Failed(String),
}

/// What the last apply or discard did.
enum Outcome {
    Applied(String),
    Declined,
    Failed(String),
    /// `flagscope.exe` is not next to `flagscope-gui.exe`.
    Missing,
    /// Pending changes were discarded; they can be restored (RF-10.4).
    Discarded(usize),
    /// A feature's components were copied to the clipboard (RF-10.8).
    Copied(usize),
    /// `LOCALAPPDATA` is not set, so no operation can be written.
    NoDataFolder,
}

/// Counts of the searched rows by state, for the filter labels.
#[derive(Default)]
struct Counts {
    all: usize,
    enabled: usize,
    disabled: usize,
    default: usize,
}

/// The window's state.
pub struct FlagscopeApp {
    section: Section,
    list: ListLoad,
    states: HashMap<FeatureId, FeatureState>,
    states_error: Option<String>,
    /// The Windows components that hold each feature (RF-10.8, AD-49).
    components: HashMap<FeatureId, Vec<String>>,
    changed: Vec<(FeatureId, FeatureState)>,
    pending: BTreeMap<FeatureId, FeatureState>,
    /// The pending changes cleared by the last discard, until another choice.
    discarded: BTreeMap<FeatureId, FeatureState>,
    filter: Option<FeatureState>,
    search: Entity<TextInput>,
    query: String,
    /// Rows shown: positions in the list, `None` for the unlisted ID searched for.
    matches: Vec<Option<usize>>,
    /// A searched feature ID that the list does not contain.
    unlisted: Option<FeatureId>,
    counts: Counts,
    outcome: Option<Outcome>,
    applying: bool,
    scroll: UniformListScrollHandle,
    /// Focus of the list; the arrow keys move [`Self::selected`] while it has it.
    list_focus: FocusHandle,
    /// The selected row, a position in [`Self::matches`].
    selected: usize,
    /// How many rows the list drew last, the size of a page for Page Up and Down.
    page: usize,
    /// The row whose state menu is open.
    menu: Option<usize>,
    /// Focus of the menu items: the three states, then "Copy components".
    menu_items: [FocusHandle; 4],
    /// Focus of the Undo action, which takes the focus after a discard.
    undo_focus: FocusHandle,
    /// Focus of the Changed by you rows; the arrow keys move
    /// [`Self::changed_selected`] while it has it.
    changed_focus: FocusHandle,
    /// The selected row of Changed by you.
    changed_selected: usize,
    changed_scroll: gpui::ScrollHandle,
}

/// The states read, the first read error, and the User-priority configurations.
type ReadStates = (
    HashMap<FeatureId, FeatureState>,
    Option<String>,
    Vec<(FeatureId, FeatureState)>,
);

/// Reads the states of `ids` and the User-priority configurations (RF-10.2,
/// RF-10.6). Runs off the window's thread after an apply (AD-42).
fn read_states(ids: &[FeatureId]) -> ReadStates {
    let mut states = HashMap::with_capacity(ids.len());
    let mut error = None;
    for &id in ids {
        match flagscope_store::feature_state(id) {
            Ok(state) => {
                states.insert(id, state);
            }
            Err(failure) => error = Some(failure.to_string()),
        }
    }
    let changed = flagscope_store::user_configured().unwrap_or_else(|failure| {
        error = Some(failure.to_string());
        Vec::new()
    });
    (states, error, changed)
}

/// `%LOCALAPPDATA%\flagscope\operations`, where operations for the elevated
/// step are written (AD-37).
fn operations_directory() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|data| PathBuf::from(data).join("flagscope").join("operations"))
}

/// The translated name of a state.
fn state_name(state: FeatureState) -> String {
    match state {
        FeatureState::Default => t("state.default", &[]),
        FeatureState::Enabled => t("state.enabled", &[]),
        FeatureState::Disabled => t("state.disabled", &[]),
    }
}

/// The states in the order the menu lists them.
const MENU_STATES: [FeatureState; 3] = [
    FeatureState::Default,
    FeatureState::Enabled,
    FeatureState::Disabled,
];

/// The position of `state` in [`MENU_STATES`].
fn menu_index(state: FeatureState) -> usize {
    MENU_STATES.iter().position(|&s| s == state).unwrap_or(0)
}

/// The state of a row: a dot in the state's colour and its name, so the
/// name, not the colour, carries the state (AD-46).
fn state_label(state: FeatureState, theme: &Theme) -> impl IntoElement {
    let dot = div().flex_none().size(px(8.)).rounded_full();
    let dot = match state {
        FeatureState::Enabled => dot.bg(theme.state_enabled),
        FeatureState::Disabled => dot.bg(theme.state_disabled),
        // A ring, not a dot: the state Windows chose, not one set by anyone.
        FeatureState::Default => dot.border_1().border_color(theme.state_default),
    };
    div()
        .flex_none()
        .w(px(84.))
        .flex()
        .items_center()
        .gap_1p5()
        .text_size(theme::TEXT_SMALL)
        .child(dot)
        .child(state_name(state))
}

/// A focusable control with the focus ring of the theme; Enter and Space
/// activate its `on_click` (GPUI's keyboard click).
fn control(id: impl Into<ElementId>, theme: &Theme) -> Stateful<Div> {
    let ring = theme.border_focused;
    div()
        .id(id)
        .tab_index(2)
        .cursor_pointer()
        .flex()
        .items_center()
        // The border is always drawn, so focusing it changes only its colour.
        .border_1()
        .border_color(gpui::transparent_black())
        .focus(move |style| style.border_color(ring))
}

/// A borderless button that shows its shape on hover, as in Zed. A selected
/// one keeps its fill under the pointer, so hover never hides the choice
/// (GPUI takes one hover style per element).
fn ghost_button(id: impl Into<ElementId>, theme: &Theme, selected: bool) -> Stateful<Div> {
    let hover = if selected {
        theme.ghost_selected
    } else {
        theme.ghost_hover
    };
    let active = theme.ghost_active;
    control(id, theme)
        .h(px(24.))
        .px_2()
        .rounded(theme::RADIUS)
        .text_size(theme::TEXT_SMALL)
        .when(selected, |this| this.bg(hover))
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(active))
}

impl FlagscopeApp {
    /// Loads the saved list and the states, and builds the window's state.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let options = ScanOptions::for_this_machine();
        // RF-10.8: where each feature lives, from this machine's scan results.
        let components = options
            .as_ref()
            .map(flagscope_scanner::components)
            .unwrap_or_default();
        let list = match options.and_then(|options| flagscope_scanner::saved_list(&options, None)) {
            Ok(list) => ListLoad::Loaded(list),
            Err(flagscope_scanner::Error::NoListForBuild { build }) => ListLoad::Missing(build),
            Err(error) => ListLoad::Failed(error.to_string()),
        };
        let ids: Vec<_> = match &list {
            ListLoad::Loaded(list) => list.features.iter().map(|f| f.id).collect(),
            _ => Vec::new(),
        };
        let (states, states_error, changed) = read_states(&ids);
        let search = cx.new(|cx| TextInput::new(t("search.placeholder", &[]), cx));
        cx.observe(&search, |this, search, cx| {
            let query = search.read(cx).text().to_owned();
            if query != this.query {
                this.query = query;
                this.refresh();
                cx.notify();
            }
        })
        .detach();
        // RF-10.7: the theme follows Windows while the window is open.
        cx.observe_window_appearance(window, |_, window, cx| {
            cx.set_global(Theme::for_appearance(window.appearance()));
            window.refresh();
        })
        .detach();
        window.focus(&search.read(cx).focus_handle(cx));
        let mut app = Self {
            section: Section::Features,
            list,
            states,
            states_error,
            components,
            changed,
            pending: BTreeMap::new(),
            discarded: BTreeMap::new(),
            filter: None,
            search,
            query: String::new(),
            matches: Vec::new(),
            unlisted: None,
            counts: Counts::default(),
            outcome: None,
            applying: false,
            scroll: UniformListScrollHandle::new(),
            list_focus: cx.focus_handle().tab_index(2).tab_stop(true),
            selected: 0,
            page: 10,
            menu: None,
            menu_items: [
                cx.focus_handle(),
                cx.focus_handle(),
                cx.focus_handle(),
                cx.focus_handle(),
            ],
            undo_focus: cx.focus_handle().tab_index(2).tab_stop(true),
            changed_focus: cx.focus_handle().tab_index(2).tab_stop(true),
            changed_selected: 0,
            changed_scroll: gpui::ScrollHandle::new(),
        };
        app.refresh();
        app
    }

    fn features(&self) -> &[Feature] {
        match &self.list {
            ListLoad::Loaded(list) => &list.features,
            _ => &[],
        }
    }

    fn state(&self, id: FeatureId) -> FeatureState {
        self.states
            .get(&id)
            .copied()
            .unwrap_or(FeatureState::Default)
    }

    /// Recomputes the searched rows, their counts, and the filtered rows. A
    /// query that is a feature ID absent from the list adds a row for that ID
    /// first, so it can be changed too (RF-10.2, AD-45). The selection goes
    /// back to the first row.
    fn refresh(&mut self) {
        let query = self.query.trim();
        self.unlisted = FeatureId::parse(query)
            .filter(|&id| !self.features().iter().any(|feature| feature.id == id));
        if let Some(id) = self.unlisted
            && !self.states.contains_key(&id)
        {
            match flagscope_store::feature_state(id) {
                Ok(state) => {
                    self.states.insert(id, state);
                }
                Err(error) => self.states_error = Some(error.to_string()),
            }
        }
        let features = self.features();
        let mut found: Vec<Option<usize>> = self.unlisted.map(|_| None).into_iter().collect();
        if query.is_empty() {
            found.extend((0..features.len()).map(Some));
        } else {
            // Positions from addresses: `search` returns references into `features`.
            let base = features.as_ptr() as usize;
            let size = size_of::<Feature>();
            found.extend(
                flagscope_core::search(features, query)
                    .into_iter()
                    .map(|feature| Some((std::ptr::from_ref(feature) as usize - base) / size)),
            );
            // Then the features of a component the query names (RF-10.8).
            let wanted = query.to_lowercase();
            let by_name: HashSet<Option<usize>> = found.iter().copied().collect();
            found.extend(
                features
                    .iter()
                    .enumerate()
                    .filter(|(index, feature)| {
                        !by_name.contains(&Some(*index))
                            && self.components.get(&feature.id).is_some_and(|names| {
                                names
                                    .iter()
                                    .any(|name| name.to_lowercase().contains(&wanted))
                            })
                    })
                    .map(|(index, _)| Some(index)),
            );
        }
        let mut counts = Counts {
            all: found.len(),
            ..Counts::default()
        };
        for &row in &found {
            match self.state(self.row_id(row)) {
                FeatureState::Enabled => counts.enabled += 1,
                FeatureState::Disabled => counts.disabled += 1,
                FeatureState::Default => counts.default += 1,
            }
        }
        let filter = self.filter;
        self.matches = found
            .into_iter()
            .filter(|&row| filter.is_none_or(|wanted| self.state(self.row_id(row)) == wanted))
            .collect();
        self.counts = counts;
        self.selected = 0;
        self.menu = None;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    /// The feature ID of a row: a list entry, or the unlisted ID searched for.
    fn row_id(&self, row: Option<usize>) -> FeatureId {
        match row {
            Some(index) => self.features()[index].id,
            None => self.unlisted.unwrap_or(FeatureId(0)),
        }
    }

    /// The name of a row, or "Not in the feature list" for an unlisted ID.
    fn row_name(&self, row: Option<usize>) -> SharedString {
        match row {
            Some(index) => self.features()[index].name.clone().into(),
            None => t("changed.unnamed", &[]).into(),
        }
    }

    /// Selects `row` and scrolls it into view from the side it moved towards.
    fn select(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(last) = self.matches.len().checked_sub(1) else {
            return;
        };
        let row = row.min(last);
        let strategy = if row >= self.selected {
            ScrollStrategy::Bottom
        } else {
            ScrollStrategy::Top
        };
        self.selected = row;
        self.scroll.scroll_to_item(row, strategy);
        cx.notify();
    }

    /// The list's keys (CA-34.3): arrows, Page Up and Down, Home and End move
    /// the selection.
    fn list_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let page = self.page.saturating_sub(1).max(1);
        let current = self.selected;
        let target = match event.keystroke.key.as_str() {
            "down" => current + 1,
            "up" => current.saturating_sub(1),
            "pagedown" => current + page,
            "pageup" => current.saturating_sub(page),
            "home" => 0,
            "end" => usize::MAX,
            _ => return,
        };
        cx.stop_propagation();
        self.select(target, cx);
    }

    /// Records `wanted` as the chosen state of `id`; choosing the state on the
    /// machine clears the pending change (RF-10.4). A choice ends the chance
    /// to restore the last discard.
    fn choose(&mut self, id: FeatureId, wanted: FeatureState, cx: &mut Context<Self>) {
        // The pending changes are being applied; they are fixed until the result.
        if self.applying {
            return;
        }
        if wanted == self.state(id) {
            self.pending.remove(&id);
        } else {
            self.pending.insert(id, wanted);
        }
        self.discarded.clear();
        self.outcome = None;
        cx.notify();
    }

    /// Clears every pending change and keeps them for Undo (RF-10.4, CA-34.4).
    /// The focus moves to Undo, since the Discard button goes away.
    fn discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.applying {
            return;
        }
        self.discarded = std::mem::take(&mut self.pending);
        self.outcome = Some(Outcome::Discarded(self.discarded.len()));
        window.focus(&self.undo_focus);
        cx.notify();
    }

    /// Restores the pending changes of the last discard; the focus returns to
    /// the list, since the Undo button goes away.
    fn undo_discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending.append(&mut self.discarded);
        self.outcome = None;
        self.focus_content(window, cx);
        cx.notify();
    }

    /// Moves the focus to the content: the list when it is drawn, else the
    /// Changed by you rows, else the search field. Used when the control that
    /// held the focus goes away.
    fn focus_content(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.section {
            Section::Changed if !self.changed.is_empty() => window.focus(&self.changed_focus),
            Section::Features
                if !self.matches.is_empty() && matches!(self.list, ListLoad::Loaded(_)) =>
            {
                window.focus(&self.list_focus);
            }
            _ => window.focus(&self.search.read(cx).focus_handle(cx)),
        }
    }

    /// Applies every pending change in one operation through the elevated step
    /// of `flagscope.exe` (RF-10.5, AD-40, AD-43).
    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut groups: Vec<(Action, Vec<FeatureId>)> = Vec::new();
        for (action, state) in [
            (Action::Enable, FeatureState::Enabled),
            (Action::Disable, FeatureState::Disabled),
            (Action::Reset, FeatureState::Default),
        ] {
            let ids: Vec<_> = self
                .pending
                .iter()
                .filter(|&(_, &s)| s == state)
                .map(|(&id, _)| id)
                .collect();
            if !ids.is_empty() {
                groups.push((action, ids));
            }
        }
        if groups.is_empty() || self.applying {
            return;
        }
        let program = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|folder| folder.join("flagscope.exe")))
            .filter(|program| program.is_file());
        let Some(program) = program else {
            self.outcome = Some(Outcome::Missing);
            cx.notify();
            return;
        };
        let Some(operations) = operations_directory() else {
            self.outcome = Some(Outcome::NoDataFolder);
            cx.notify();
            return;
        };
        let operation = Operation::Change(groups);
        let mut ids: Vec<_> = self.features().iter().map(|f| f.id).collect();
        // Unlisted IDs with a pending change are read again too.
        ids.extend(self.pending.keys().copied());
        ids.sort_unstable();
        ids.dedup();
        self.applying = true;
        self.discarded.clear();
        self.outcome = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let (result, states) = cx
                .background_executor()
                .spawn(async move {
                    let result = flagscope_store::request(&program, &operations, &operation);
                    (result, read_states(&ids))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let (states, states_error, changed) = states;
                this.states = states;
                this.states_error = states_error;
                this.changed = changed;
                this.applying = false;
                this.outcome = Some(match result {
                    Ok(message) => {
                        this.pending.clear();
                        Outcome::Applied(snapshot_name(&message))
                    }
                    Err(flagscope_store::Error::Declined) => Outcome::Declined,
                    Err(error) => Outcome::Failed(error_detail(&error.to_string())),
                });
                let selected = this.selected;
                this.refresh();
                this.select(selected, cx);
                // The apply bar, which held the focus, goes away once nothing is pending.
                if this.pending.is_empty() {
                    this.focus_content(window, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The build of the saved list, or of the machine when no list is saved.
    fn build(&self) -> Option<Build> {
        match &self.list {
            ListLoad::Loaded(list) => Some(list.build),
            ListLoad::Missing(build) => Some(*build),
            ListLoad::Failed(_) => None,
        }
    }

    /// The title bar (AD-47): name and build where the window is dragged, and
    /// the caption buttons Windows draws in every application.
    fn title_bar(&self, window: &Window, theme: &Theme) -> impl IntoElement {
        let caption = |id: &'static str, area: WindowControlArea, glyph: &'static str| {
            let close = area == WindowControlArea::Close;
            let (hover_bg, hover_text) = if close {
                (theme.close_hover, theme.text_on_close)
            } else {
                (theme.caption_hover, theme.text)
            };
            div()
                .id(id)
                .w(theme::CAPTION_BUTTON_WIDTH)
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .window_control_area(area)
                .font_family(theme::ICON_FONT)
                .text_size(px(10.))
                .text_color(theme.text_muted)
                .hover(move |style| style.bg(hover_bg).text_color(hover_text))
                .child(glyph)
        };
        let maximized = window.is_maximized();
        let maximize = if maximized { "\u{E923}" } else { "\u{E922}" };
        div()
            .id("title-bar")
            .flex_none()
            .h(theme::TITLE_BAR_HEIGHT)
            .flex()
            .items_center()
            // Occlude, so no focusable element under the bar takes the presses
            // Windows needs to drag the window and run its buttons.
            .occlude()
            // A strip with no control area along the top, where Windows resizes.
            .when(!window.is_maximized(), |bar| bar.pt(px(4.)))
            .bg(theme.title_bar)
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .id("title-drag")
                    .flex_1()
                    .h_full()
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_2()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("app.name", &[])),
                    )
                    .children(self.build().map(|build| {
                        div()
                            .text_size(theme::TEXT_SMALL)
                            .text_color(theme.text_muted)
                            .child(t("nav.build", &[("build", &build.to_string())]))
                    })),
            )
            // Windows answers a press on a button from the last pointer move GPUI
            // saw, which can still be the drag area; the click acts the same way
            // whatever Windows answered, and stops Windows acting a second time.
            .child(
                caption("minimize", WindowControlArea::Min, "\u{E921}").on_click(
                    |_, window, cx| {
                        cx.stop_propagation();
                        window.minimize_window();
                    },
                ),
            )
            // GPUI 0.2.2 cannot restore a window, so restoring stays Windows' own.
            .child(
                caption("maximize", WindowControlArea::Max, maximize).when(!maximized, |this| {
                    this.on_click(|_, window, cx| {
                        cx.stop_propagation();
                        window.zoom_window();
                    })
                }),
            )
            .child(
                caption("close", WindowControlArea::Close, "\u{E8BB}").on_click(|_, _, cx| {
                    cx.stop_propagation(); // The only window: closing it ends the application.
                    cx.quit();
                }),
            )
    }

    /// The panel of sections, as Zed's project panel.
    fn panel(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let item = |id: &'static str,
                    section: Section,
                    label: String,
                    count: usize,
                    cx: &mut Context<Self>| {
            let selected = self.section == section;
            ghost_button(id, theme, selected)
                .w_full()
                .h(px(28.))
                .justify_between()
                .text_size(theme::TEXT_UI)
                // A fill and a heavier label, as the filters, so not by colour alone;
                // the fill stays under the pointer.
                .when(selected, |this| this.font_weight(FontWeight::SEMIBOLD))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.section = section;
                    cx.notify();
                }))
                .child(label)
                .child(
                    div()
                        .text_size(theme::TEXT_SMALL)
                        .text_color(theme.text_muted)
                        .child(grouped(count)),
                )
        };
        div()
            .w(px(200.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_0p5()
            .p_1p5()
            .bg(theme.panel)
            .border_r_1()
            .border_color(theme.border)
            .child(item(
                "nav-features",
                Section::Features,
                t("nav.features", &[]),
                self.features().len(),
                cx,
            ))
            .child(item(
                "nav-changed",
                Section::Changed,
                t("nav.changed", &[]),
                self.changed.len(),
                cx,
            ))
    }

    /// One option of the state filter; the chosen one has a fill and a heavier
    /// label, so it is not told by colour alone.
    fn filter_option(
        &self,
        id: &'static str,
        filter: Option<FeatureState>,
        label: String,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = self.filter == filter;
        ghost_button(id, theme, selected)
            .gap_1()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.filter = filter;
                this.refresh();
                cx.notify();
            }))
            .when(selected, |this| this.font_weight(FontWeight::SEMIBOLD))
            .child(label)
    }

    /// A message centred in the content, with an optional second line.
    fn notice(title: String, body: Option<String>, theme: &Theme) -> AnyElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_1()
            .p_6()
            // The content's surface, also when the notice is the whole section.
            .bg(theme.surface)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .children(body.map(|body| {
                div()
                    .max_w(px(480.))
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme.text_muted)
                    .child(body)
            }))
            .into_any_element()
    }

    fn features_section(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let list = match &self.list {
            ListLoad::Loaded(list) => list,
            ListLoad::Missing(build) => {
                let build = build.to_string();
                return Self::notice(
                    t("list.none.title", &[("build", &build)]),
                    Some(t("list.none.body", &[])),
                    theme,
                );
            }
            ListLoad::Failed(error) => {
                return Self::notice(t("list.error", &[("error", error)]), None, theme);
            }
        };
        let build = list.build.to_string();
        let toolbar = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_3()
            .gap_y_1p5()
            .px_3()
            .py_1p5()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex_1()
                    .min_w(px(240.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::TEXT_SMALL)
                            .text_color(theme.text_muted)
                            .child(t("search.label", &[])),
                    )
                    .child(self.search.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .child(self.filter_option(
                        "filter-all",
                        None,
                        t("filter.all", &[("count", &grouped(self.counts.all))]),
                        theme,
                        cx,
                    ))
                    .child(self.filter_option(
                        "filter-enabled",
                        Some(FeatureState::Enabled),
                        t(
                            "filter.enabled",
                            &[("count", &grouped(self.counts.enabled))],
                        ),
                        theme,
                        cx,
                    ))
                    .child(self.filter_option(
                        "filter-disabled",
                        Some(FeatureState::Disabled),
                        t(
                            "filter.disabled",
                            &[("count", &grouped(self.counts.disabled))],
                        ),
                        theme,
                        cx,
                    ))
                    .child(self.filter_option(
                        "filter-default",
                        Some(FeatureState::Default),
                        t(
                            "filter.default",
                            &[("count", &grouped(self.counts.default))],
                        ),
                        theme,
                        cx,
                    )),
            );
        let header = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .justify_between()
            .gap_x_4()
            .px_3()
            .py_1()
            .text_size(theme::TEXT_SMALL)
            .text_color(theme.text_muted)
            .border_b_1()
            .border_color(theme.border_variant)
            .child(tn("results", self.matches.len(), &[("build", &build)]))
            // With no row, the notice below carries the hint instead.
            .when(!self.matches.is_empty(), |this| {
                this.child(t("search.hint", &[]))
            });
        let body = if self.matches.is_empty() {
            let query = [("query", self.query.trim())];
            Self::notice(
                if self.query.trim().is_empty() {
                    t("results.none.state", &[])
                } else if self.filter.is_some() {
                    t("results.none.filtered", &query)
                } else {
                    t("results.none", &query)
                },
                Some(t("search.hint", &[])),
                theme,
            )
        } else {
            div()
                .id("feature-list")
                .flex_1()
                .min_h_0()
                .track_focus(&self.list_focus)
                .on_key_down(cx.listener(Self::list_key))
                // Scrolling could take away the row that draws the open menu.
                .on_scroll_wheel(cx.listener(|this, _, window, cx| {
                    if this.menu.is_some() {
                        this.close_menu(window, cx);
                    }
                }))
                // Enter and Space open the selected row's menu on release: GPUI
                // clicks the focused element on key up, which would otherwise be
                // the menu item the press just focused.
                .on_key_up(cx.listener(|this, event: &KeyUpEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space")
                        && !event.keystroke.modifiers.modified()
                    {
                        cx.stop_propagation();
                        this.open_menu(this.selected, window, cx);
                    }
                }))
                .child(
                    uniform_list(
                        "feature-rows",
                        self.matches.len(),
                        cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                            this.page = range.len();
                            let theme = cx.global::<Theme>().clone();
                            range
                                .map(|row| this.row(row, &theme, window, cx))
                                .collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(self.scroll.clone())
                    .h_full(),
                )
                .into_any_element()
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .child(toolbar)
            .child(header)
            .children(self.states_error.as_ref().map(|error| {
                div()
                    .flex_none()
                    .px_3()
                    .py_1()
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme.error)
                    .child(t("states.error", &[("error", error)]))
            }))
            .child(body)
            .into_any_element()
    }

    /// One feature row: ID, name, the pending mark, the chosen state, and the
    /// "⋯" button that opens the state menu (AD-45). Keyboard users reach the
    /// menu with the list's Enter, so the button is not a Tab stop.
    fn row(
        &self,
        row: usize,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entry = self.matches[row];
        let id = self.row_id(entry);
        let name = self.row_name(entry);
        let on_machine = self.state(id);
        let chosen = self.pending.get(&id).copied().unwrap_or(on_machine);
        let pending = chosen != on_machine;
        let selected = row == self.selected;
        let focused = selected && self.list_focus.is_focused(window);
        let open = self.menu == Some(row);
        let hover = theme.ghost_hover;
        let open_bg = theme.ghost_active;
        let trigger = div()
            .id(("menu", row))
            .flex_none()
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme::RADIUS)
            .cursor_pointer()
            .text_color(theme.text_muted)
            // While its menu is open the fill stays under the pointer.
            .when(open, |this| this.bg(open_bg))
            .hover(move |style| style.bg(if open { open_bg } else { hover }))
            .on_click(cx.listener(move |this, _, window, cx| {
                // The row's own click would take the focus back to the list.
                cx.stop_propagation();
                this.select(row, cx);
                this.open_menu(row, window, cx);
            }))
            .child("⋯");
        div()
            .id(("row", row))
            .w_full()
            .h(px(ROW_HEIGHT))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .border_1()
            .border_color(if focused {
                theme.border_focused.into()
            } else {
                gpui::transparent_black()
            })
            .when(selected, |this| this.bg(theme.ghost_selected))
            .when(!selected, |this| this.hover(move |style| style.bg(hover)))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.list_focus);
                this.select(row, cx);
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(84.))
                    .font_family(theme::MONOSPACE)
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme.text_muted)
                    .child(id.to_string()),
            )
            // The full name of a cut name is in the status bar when selected.
            .child(div().flex_1().min_w_0().truncate().child(name))
            .when(pending, |this| {
                this.child(
                    div()
                        .flex_none()
                        .px_1p5()
                        .rounded(theme::RADIUS)
                        .bg(theme.pending_background)
                        .text_color(theme.pending_text)
                        .text_size(theme::TEXT_SMALL)
                        .child(match on_machine {
                            FeatureState::Default => t("row.was.default", &[]),
                            FeatureState::Enabled => t("row.was.enabled", &[]),
                            FeatureState::Disabled => t("row.was.disabled", &[]),
                        }),
                )
            })
            .child(state_label(chosen, theme))
            .child(div().flex_none().child(trigger).when(open, |this| {
                this.child(
                    deferred(
                        anchored()
                            .anchor(Corner::TopRight)
                            .snap_to_window_with_margin(px(8.))
                            .child(self.state_menu(id, chosen, theme, cx)),
                    )
                    .with_priority(1),
                )
            }))
            .into_any_element()
    }

    /// Opens the state menu of `row`, with the focus on its chosen state.
    fn open_menu(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&entry) = self.matches.get(row) else {
            return;
        };
        if self.applying {
            return;
        }
        if self.menu == Some(row) {
            self.close_menu(window, cx);
            return;
        }
        let id = self.row_id(entry);
        let chosen = self
            .pending
            .get(&id)
            .copied()
            .unwrap_or_else(|| self.state(id));
        self.menu = Some(row);
        // The menu is drawn by its row, so the row must be in view.
        self.scroll.scroll_to_item(row, ScrollStrategy::Top);
        window.focus(&self.menu_items[menu_index(chosen)]);
        cx.notify();
    }

    /// Closes the state menu and returns the focus to the list.
    fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        window.focus(&self.list_focus);
        cx.notify();
    }

    /// The menu of the three states: arrows move, Enter or Space chooses,
    /// Escape closes, and a click outside closes it.
    fn state_menu(
        &self,
        id: FeatureId,
        chosen: FeatureState,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // The copy item is there only for a feature with known components.
        let components = self.components.get(&id).cloned();
        let count = if components.is_some() { 4 } else { 3 };
        let items: Vec<FocusHandle> = self.menu_items[..count].to_vec();
        let hover = theme.ghost_hover;
        let ring = theme.border_focused;
        let focus_bg = theme.ghost_selected;
        let item = |index: usize, id: ElementId| {
            div()
                .id(id)
                .track_focus(&self.menu_items[index])
                .h(px(28.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(theme::RADIUS)
                .border_1()
                .border_color(gpui::transparent_black())
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .focus(move |style| style.bg(focus_bg).border_color(ring))
        };
        div()
            .id("state-menu")
            .mt(px(28.))
            .w(px(168.))
            .p_1()
            .flex()
            .flex_col()
            .bg(theme.elevated_surface)
            .border_1()
            .border_color(theme.border)
            .rounded(theme::RADIUS_MENU)
            .shadow_md()
            .text_size(theme::TEXT_UI)
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close_menu(window, cx)))
            // Tab is bound to these actions, which run before any key listener;
            // leaving the menu closes it, as Escape does.
            .on_action(cx.listener(|this, _: &FocusNext, window, cx| this.close_menu(window, cx)))
            .on_action(
                cx.listener(|this, _: &FocusPrevious, window, cx| this.close_menu(window, cx)),
            )
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                // No key reaches the list behind the menu, which would move or
                // scroll away the row that draws it.
                cx.stop_propagation();
                let forward = match event.keystroke.key.as_str() {
                    "escape" => {
                        this.close_menu(window, cx);
                        return;
                    }
                    "down" => true,
                    "up" => false,
                    _ => return,
                };
                let current = items
                    .iter()
                    .position(|item| item.is_focused(window))
                    .unwrap_or(0);
                let next = if forward {
                    (current + 1) % items.len()
                } else {
                    (current + items.len() - 1) % items.len()
                };
                window.focus(&items[next]);
            }))
            .children(MENU_STATES.iter().enumerate().map(|(index, &state)| {
                let selected = state == chosen;
                item(index, ("state-option", index).into())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        // The menu sits inside the list, whose key-up would reopen it.
                        cx.stop_propagation();
                        this.choose(id, state, cx);
                        this.close_menu(window, cx);
                    }))
                    // A heavier label, not only position, shows the chosen state.
                    .when(selected, |this| this.font_weight(FontWeight::SEMIBOLD))
                    .child(state_label(state, theme))
            }))
            // RF-10.8: the whole list of components, which the status bar may
            // shorten, reachable by keyboard and pasted anywhere.
            .children(components.map(|names| {
                let label = tn("action.copy_components", names.len(), &[]);
                div()
                    .flex()
                    .flex_col()
                    .child(div().my_1().h(px(1.)).bg(theme.border_variant))
                    .child(
                        item(3, "copy-components".into())
                            .text_size(theme::TEXT_SMALL)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    names.join(&t("list.separator", &[])),
                                ));
                                this.outcome = Some(Outcome::Copied(names.len()));
                                this.close_menu(window, cx);
                            }))
                            .child(label),
                    )
            }))
    }

    fn changed_section(
        &self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let names: HashMap<FeatureId, &str> = self
            .features()
            .iter()
            .map(|f| (f.id, f.name.as_str()))
            .collect();
        let header = div()
            .flex_none()
            .px_3()
            .py_1p5()
            .flex()
            .flex_col()
            .gap_0p5()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("nav.changed", &[])),
            )
            .child(
                div()
                    .text_size(theme::TEXT_SMALL)
                    .text_color(theme.text_muted)
                    .child(t("changed.intro", &[])),
            );
        let body = if self.changed.is_empty() {
            Self::notice(
                t("changed.empty.title", &[]),
                Some(t("changed.empty.body", &[])),
                theme,
            )
        } else {
            let focused = self.changed_focus.is_focused(window);
            let hover = theme.ghost_hover;
            div()
                .id("changed-rows")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.changed_scroll)
                // Keyboard path to rows past the edge (WCAG 2.1.1), as in the list.
                .track_focus(&self.changed_focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    let last = this.changed.len().saturating_sub(1);
                    let current = this.changed_selected;
                    let target = match event.keystroke.key.as_str() {
                        "down" => current + 1,
                        "up" => current.saturating_sub(1),
                        "pagedown" => current + 10,
                        "pageup" => current.saturating_sub(10),
                        "home" => 0,
                        "end" => last,
                        _ => return,
                    };
                    cx.stop_propagation();
                    this.changed_selected = target.min(last);
                    this.changed_scroll.scroll_to_item(this.changed_selected);
                    cx.notify();
                }))
                .children(
                    self.changed
                        .iter()
                        .enumerate()
                        .map(|(index, &(id, state))| {
                            let name: SharedString = names.get(&id).map_or_else(
                                || t("changed.unnamed", &[]).into(),
                                |name| SharedString::from(name.to_string()),
                            );
                            let selected = index == self.changed_selected;
                            div()
                                .id(("changed-row", index))
                                .min_h(px(ROW_HEIGHT))
                                .px_3()
                                .py_1()
                                .flex()
                                .items_center()
                                .gap_3()
                                .border_1()
                                // No separators, as in the feature list; the ring marks focus.
                                .border_color(if selected && focused {
                                    theme.border_focused.into()
                                } else {
                                    gpui::transparent_black()
                                })
                                .when(selected, |this| this.bg(theme.ghost_selected))
                                .when(!selected, |this| this.hover(move |style| style.bg(hover)))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.changed_selected = index;
                                    window.focus(&this.changed_focus);
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(84.))
                                        .font_family(theme::MONOSPACE)
                                        .text_size(theme::TEXT_SMALL)
                                        .text_color(theme.text_muted)
                                        .child(id.to_string()),
                                )
                                // Not a virtualized list, so a long name wraps instead of being cut.
                                .child(div().flex_1().min_w_0().child(name))
                                .child(state_label(state, theme))
                        }),
                )
                .into_any_element()
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .child(header)
            .child(body)
            .into_any_element()
    }

    /// The result of the last apply or discard, with Undo after a discard.
    fn outcome_line(&self, theme: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        // Every result says in its words whether it failed ("Unable to…",
        // "…were declined. No feature state was changed."), so the error colour
        // is never the only cue; the others take the text colour (green is the
        // Enabled state only).
        let (error, text) = match self.outcome.as_ref()? {
            Outcome::Applied(snapshot) => (false, t("result.applied", &[("snapshot", snapshot)])),
            Outcome::Declined => (true, t("result.declined", &[])),
            Outcome::Missing => (true, t("result.missing", &[])),
            Outcome::NoDataFolder => (true, t("result.no_data_folder", &[])),
            Outcome::Failed(error) => (true, t("result.failed", &[("error", error)])),
            Outcome::Discarded(count) => (false, tn("result.discarded", *count, &[])),
            Outcome::Copied(count) => (false, tn("result.copied", *count, &[])),
        };
        let color = if error { theme.error } else { theme.text };
        let discarded = matches!(self.outcome, Some(Outcome::Discarded(_)));
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_1p5()
                .bg(theme.elevated_surface)
                .border_t_1()
                .border_color(theme.border)
                .text_size(theme::TEXT_SMALL)
                .child(div().flex_1().min_w_0().text_color(color).child(text))
                .when(discarded, |this| {
                    this.child(
                        ghost_button("undo-discard", theme, false)
                            .flex_none()
                            .text_color(theme.text_accent)
                            .track_focus(&self.undo_focus)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.undo_discard(window, cx)),
                            )
                            .child(t("action.undo", &[])),
                    )
                })
                .into_any_element(),
        )
    }

    /// The pending changes and the two actions on them, above the status bar.
    fn apply_bar(&self, theme: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.pending.is_empty() && !self.applying {
            return None;
        }
        let accent = theme.accent;
        let accent_hover = theme.accent_hover;
        let accent_active = theme.accent_active;
        // On the accent fill the usual ring colour would vanish.
        let ring_on_accent = theme.focus_on_accent;
        Some(
            div()
                .flex_none()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_x_3()
                .gap_y_1p5()
                .px_3()
                .py_1p5()
                .bg(theme.elevated_surface)
                .border_t_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w(px(240.))
                        .flex_1()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(tn(
                            "pending",
                            self.pending.len(),
                            &[],
                        )))
                        .child(
                            div()
                                .text_size(theme::TEXT_SMALL)
                                .text_color(theme.text_muted)
                                .child(t("pending.note", &[])),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        // While applying, the pending changes are fixed (RF-10.5).
                        .when(!self.applying, |this| {
                            this.child(
                                ghost_button("discard", theme, false)
                                    .border_color(theme.border_control)
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.discard(window, cx)),
                                    )
                                    .child(t("action.discard", &[])),
                            )
                        })
                        .child(
                            control("apply", theme)
                                .h(px(24.))
                                .px_2()
                                .rounded(theme::RADIUS)
                                .text_size(theme::TEXT_SMALL)
                                .font_weight(FontWeight::SEMIBOLD)
                                .bg(accent)
                                .text_color(theme.text_on_accent)
                                .hover(move |style| style.bg(accent_hover))
                                .active(move |style| style.bg(accent_active))
                                .focus(move |style| style.border_color(ring_on_accent))
                                .on_click(cx.listener(|this, _, window, cx| this.apply(window, cx)))
                                .child(if self.applying {
                                    t("action.applying", &[])
                                } else {
                                    t("action.apply", &[])
                                }),
                        ),
                )
                .into_any_element(),
        )
    }

    /// The status bar: the selected feature's full name, ID, and components, so
    /// a name cut in its row can always be read whole (RF-10.8).
    fn status_bar(&self, theme: &Theme) -> impl IntoElement {
        let selection = (self.section == Section::Features)
            .then(|| self.matches.get(self.selected))
            .flatten()
            .map(|&entry| {
                let id = self.row_id(entry);
                let name = self.row_name(entry);
                let id = id.to_string();
                let Some(names) = self.components.get(&self.row_id(entry)) else {
                    return t("status.selection", &[("name", &name), ("id", &id)]);
                };
                // At most three components fit; the row's menu copies them all.
                let shown =
                    names[..names.len().min(STATUS_COMPONENTS)].join(&t("list.separator", &[]));
                let components = if names.len() > STATUS_COMPONENTS {
                    tn(
                        "status.components.more",
                        names.len() - STATUS_COMPONENTS,
                        &[("components", &shown)],
                    )
                } else {
                    shown
                };
                t(
                    "status.selection.components",
                    &[("name", &name), ("id", &id), ("components", &components)],
                )
            });
        div()
            .flex_none()
            .h(theme::STATUS_BAR_HEIGHT)
            .px_3()
            .flex()
            .items_center()
            .bg(theme.status_bar)
            .border_t_1()
            .border_color(theme.border)
            .text_size(theme::TEXT_SMALL)
            .text_color(theme.text_muted)
            .children(selection.map(|text| div().min_w_0().truncate().child(text)))
    }
}

/// The detail of a failure, for `{error}` inside a sentence: without the
/// command line's leading `Error: ` and its last period.
fn error_detail(message: &str) -> String {
    let message = message.trim();
    message
        .strip_prefix("Error: ")
        .unwrap_or(message)
        .trim_end_matches('.')
        .to_owned()
}

/// The snapshot name in the elevated step's message, which ends with
/// `flagscope revert <name>.`; the whole message if the name is not found.
fn snapshot_name(message: &str) -> String {
    message
        .split("flagscope revert ")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .map_or_else(
            || message.trim().to_owned(),
            |name| name.trim_end_matches('.').to_owned(),
        )
}

impl Render for FlagscopeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<Theme>().clone();
        let content = match self.section {
            Section::Features => self.features_section(&theme, cx),
            Section::Changed => self.changed_section(&theme, window, cx),
        };
        div()
            .on_action(cx.listener(|_, _: &FocusNext, window, _| window.focus_next()))
            .on_action(cx.listener(|_, _: &FocusPrevious, window, _| window.focus_prev()))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.text)
            .font_family(theme::UI_FONT)
            .text_size(theme::TEXT_UI)
            .child(self.title_bar(window, &theme))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.panel(&theme, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(content)
                            .children(self.outcome_line(&theme, cx))
                            .children(self.apply_bar(&theme, cx)),
                    ),
            )
            .child(self.status_bar(&theme))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_snapshot_name_is_taken_from_the_message() {
        let message = "Applied `enable 1` in the runtime and boot stores. Snapshot taken before it: \
                       2026-11-29T05-23-51Z-enable. Undo it with `flagscope revert 2026-11-29T05-23-51Z-enable`. \
                       Most features take effect after a reboot.\n";
        assert_eq!(snapshot_name(message), "2026-11-29T05-23-51Z-enable");
        assert_eq!(snapshot_name("other"), "other");
    }

    #[test]
    fn an_error_detail_fits_inside_a_sentence() {
        assert_eq!(
            error_detail("Error: feature store operation failed: denied.\n"),
            "feature store operation failed: denied"
        );
        assert_eq!(error_detail("plain"), "plain");
    }
}
