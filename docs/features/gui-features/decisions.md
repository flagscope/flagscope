> Status: approved
> Last updated: 2026-12-01
> Mode: new-feature

# Decisions: gui-features

## AD-39: A `flagscope-gui` binary crate on `gpui` 0.2.2, pinned exactly

Date: 2026-11-29
Context: `docs/03-architecture.md` plans a `flagscope-gui` binary crate for the user interface. `gpui` 0.2.2 is the only release on crates.io (Apache-2.0); Zed has announced a new release with a different crate layout. A throwaway program built and ran it on the user's machine (`docs/01-scope.md`). AD-11 accepts only dependencies under licences compatible with GPL-3.0 that build with the standard Windows Rust toolchain.
Alternatives considered:
- `gpui-ce` 0.3.0, a community fork for standalone applications: newer, but not Zed's, and with a smaller group maintaining it.
- Build from Zed's Git repository: the newest code, but not a published release, and every update is a moving target.
Decision: `flagscope-gui` is a binary crate producing `flagscope-gui.exe`, with the Windows subsystem (no console window). It depends on `flagscope-core`, `flagscope-scanner` (the saved list and the installed build), and `flagscope-store` (states, changes, elevation), never the reverse. `gpui = "=0.2.2"` is a workspace dependency pinned to that exact version. Before the first commit of HU-30, the licences of every crate `gpui` brings in are listed with `cargo metadata` and checked against AD-11; an incompatible one stops the story and goes back to the user.
Consequences: checked on 2026-11-29 with `cargo metadata` and `cargo tree --target x86_64-pc-windows-msvc`: every crate the Windows build gains from `gpui` is under MIT, Apache-2.0, BSD-2/3-Clause, Zlib, ISC, Unicode-3.0, CC0-1.0, 0BSD, or a choice including one of them; the three MPL-2.0 crates (`dwrote`, `option-ext`, `cbindgen`) are used only on other platforms, and the CDLA-Permissive-2.0 crate (`webpki-root-certs`) comes from `ureq`, accepted since `find-feature-ids`. The library crates keep building without the GUI (RNF-05). Moving to a newer GPUI is a decision of its own. Building `gpui` adds about four and a half minutes to a clean build, also in continuous integration.
Status: active

## AD-40: The request for the elevated step moves into `flagscope-store`; the elevated step stays in `flagscope.exe`

Date: 2026-11-29
Context: applying pending changes (RF-10.5) needs the elevated step of AD-37, which is the hidden `apply` command of `flagscope.exe`. The half that writes the operation file, starts the elevated process, waits, and reads the result lives today in `flagscope-cli` (`run_operation`).
Alternatives considered:
- Copy `run_operation` into `flagscope-gui`: no change to the command line, but two copies of the trust-boundary code that must stay identical.
- Give `flagscope-gui.exe` its own hidden `apply` command: no sibling executable needed, but two programs able to change feature states with administrator rights, and two input validators to keep identical.
Decision: the unelevated half moves into `flagscope-store` as one function that takes the elevated program's path and the operation and returns the snapshot name or the error, and both binaries call it. `flagscope-gui.exe` names `flagscope.exe` in its own folder as the elevated program, so `flagscope.exe` stays the only program with an `apply` step.
Consequences: the two executables ship together, in one folder. Moving the code reopens the criteria of `toggle-features-safely` that cover it (CA-27.1) as blocked until they are observed again; CA-31.4 observes the same path from the window, and CA-27.1 is observed again from the command line in the same session.
Status: active

## AD-41: Translation resources are `key = text` files embedded at build time, chosen by `FLAGSCOPE_LANG`

Date: 2026-11-29
Context: RNF-02.1 asks that every text come from translation resources and that adding a language change no file outside them. Only English exists today. Reading the Windows display language needs a Windows API call, and the workspace allows `unsafe` only in the FFI module of `flagscope-store` (`docs/03-architecture.md`, "Lints").
Alternatives considered:
- Project Fluent (`fluent-bundle`): the standard for plurals and grammar, but a dependency tree for a handful of strings in one language.
- Load language files from a folder next to the executable at run time: no rebuild to add a language, but one more folder to ship and to find.
Decision: each language is one file `crates/flagscope-gui/i18n/<language tag>.txt` of `key = text` lines, with `key.one` and `key.other` for counts. A build script embeds every file in that folder, so a new file needs no code change. The language is the `FLAGSCOPE_LANG` environment variable when it names an embedded file, otherwise English. The test language of CA-33.1 is `qps` (pseudo-locale), whose file wraps every English text in `[[` and `]]`. A missing key in a language falls back to English, and a missing English key shows the key itself and fails the test `every_key_in_the_code_is_in_english`.
Consequences: no new dependency. Following the Windows display language is a later decision, with its FFI in `flagscope-store`. The format is ours; moving to Fluent later means converting files, not code.
Status: active

## AD-42: The list is a `uniform_list`, and the search field starts from GPUI's own text input example

Date: 2026-11-29
Context: the Features section shows up to 7,402 rows (RF-10.2) and needs a search field. `gpui` 0.2.2 provides `uniform_list`, which draws only the rows in view, but no ready text input: its `examples/input.rs` (Apache-2.0) shows one built on GPUI's text input handling.
Alternatives considered:
- A component library on GPUI (for example `gpui-component`): ready inputs and lists, but tied to its own GPUI version, and a large dependency.
- Draw every row in a scrollable `div`: simpler, but 7,402 rows laid out each frame.
Decision: rows are drawn with `uniform_list`. The search field is adapted from `examples/input.rs` of `gpui` 0.2.2, kept in its own module with the Apache-2.0 notice of its origin, reduced to one line of text. The states of all listed IDs are read once at start, and again after applying, off the window's thread.
Consequences: about 600 lines of input code to maintain; a newer GPUI may ship its own input, which would replace it. The Apache-2.0 notice is kept in that module, as the licence requires.
Status: active

## AD-43: One operation can hold several groups of changes

Date: 2026-11-29
Context: RF-10.5 applies all pending changes in one operation, with one snapshot and one elevation prompt, but pending changes can mix enabling, disabling, and resetting. AD-37's operation line held one action and its IDs.
Alternatives considered:
- One operation per action: no format change, but up to three snapshots and three elevation prompts for one apply.
- A new line form per ID (`1=enabled 2=disabled`): flat, but a second grammar beside the one the command line already writes.
Decision: an operation line is one or more groups `enable|disable|reset <ID>...` separated by `; ` (for example `enable 1 2; disable 3`), with no ID in two groups; `revert <name>` is unchanged. A snapshot of several groups is named with `change`. The command line still writes one group.
Consequences: the elevated step validates the longer form with the same rules (AD-37). Changing the parser reopens CA-27.2 of `toggle-features-safely` until it is observed again; the unit tests of `Operation::parse` cover the new cases.
Status: active

## AD-44: The window has no screen-reader support while it is built on GPUI 0.2.2

Date: 2026-11-29
Context: `gpui` 0.2.2 exposes no accessibility tree (UI Automation) on Windows, so a screen reader announces no control, name, role, or state in the window. No requirement sets an accessibility target (`requirements.md`), and GPUI is a constraint the user set (`docs/00-context.md`).
Alternatives considered:
- Another toolkit with UI Automation support: fixes it, but drops a stated constraint.
- Wait for a GPUI release with accessibility: nothing confirms one is coming.
Decision: recorded as a known limitation, chosen by the user on 2026-11-29. Every task the window offers stays available from the command line, which screen readers can use.
Consequences: `better-interface` reviews of the window record this as an accepted limitation, not a finding; every other accessibility rule (keyboard, focus, contrast, state not by colour alone) is still applied. Moving to a GPUI version with accessibility support is a later decision.
Status: active

## AD-45: A row shows its state as a label and changes it through a "⋯" menu; an unlisted ID searched for gets a row

Date: 2026-11-30
Context: each of up to 7,402 rows needs a way to choose one of three states. Verifying HU-31 uses IDs `1` and `2`, because no binary uses them, and they are not in the feature list, so a window that searches only the list cannot show them.
Alternatives considered:
- Three buttons on every row (Default, Enabled, Disabled): one click to change, but repeated on thousands of rows and harder to read.
- Show the three buttons only on the selected or hovered row: less noise, but controls that appear and disappear, and no visible cue for keyboard users.
- Test HU-31 on real features instead of unlisted IDs: no design change, but the test would change features Windows uses.
Decision: each row shows its chosen state as a label (AD-46), and a "⋯" button opens a menu of the three states, with the chosen one in a heavier label. A click on "⋯", or Enter or Space on the selected row, opens it with the focus on the chosen state; the arrow keys move; Enter or Space chooses; Escape, Tab, or a click outside closes it, and the focus returns to the list. "⋯" is not a Tab stop: keyboard users reach the menu through the selected row. When the search is a feature ID absent from the list, a row for it comes first, named "Not in the feature list", and can be changed like any other. Chosen by the user on 2026-11-29 (menu) and 2026-11-30 (unlisted row).
Consequences: changing a state takes one more click. IDs known from elsewhere (articles, ViVeTool) can be changed from the window even when the build's list has no name for them. GPUI 0.2.2 has no menu component, so the menu is ours (`app.rs`, `state_menu`).
Status: active

## AD-46: The window follows Zed's interface, in Zed's One Light and One Dark colours

Date: 2026-11-30
Context: the user asked for the window to look like Zed, which is also built on GPUI, in light and dark. The window lists up to 7,402 features, so it must be dense and keyboard-friendly, and it must keep WCAG 2.2 contrast.
Alternatives considered:
- A component library built on GPUI (`gpui-component`): ready-made Zed-like widgets, but tied to its own GPUI version, which AD-42 already declined.
- Copy Zed's colours exactly: the closest look, but many of Zed's text, edge, and focus colours measure below WCAG 2.2 (for example `text.placeholder` 3.65:1 and `border.focused` 2.47:1 in One Dark).
Decision: the window has Zed's structure and sizes: a 32 px title bar (AD-47), a 200 px panel of sections, the content on Zed's editor surface, and a 28 px status bar, on one family of neutral surfaces with 1 px borders; 28 px rows with the ID in a monospaced column, borderless ("ghost") buttons with 4 px corners (Discard adds the control edge, and Apply, the one primary action, is filled with the accent), menus with 8 px corners, 14 px interface text and 12 px secondary text (Zed's `text_ui` and `text_ui_sm`). The colours are Zed's One Light and One Dark (MIT, Copyright (c) 2014 GitHub Inc., notice kept in `theme.rs`); every colour drawn as text, a control's edge, or the focus ring was moved in OKLCH lightness, keeping its hue, until it passes 4.5:1 or 3:1 on every surface it sits on. A state is a dot and its name: green for Enabled, grey for Disabled, an empty ring for Default; Zed's yellow `modified` marks a pending change ("Was …"), and red is left for errors and the close button's hover. The chosen section and filter show a fill and a heavier label, and the chosen state in the menu a heavier label. Every result says in its words what happened; errors take the error colour, the other results the text colour. Selecting a row and keyboard movement work as in Zed's lists; the status bar shows the selected feature's full name, ID, and components (AD-49). The faces are Windows' own, Segoe UI and Cascadia Mono, instead of Zed's IBM Plex Sans and Lilex. The direction was asked for by the user on 2026-11-30.
Consequences: Zed's own fonts would bring the look closer, at the cost of font files and their OFL notices in the repository, a later decision. The contrast of every pair is recorded in `docs/04-quality.md`.
Status: active

## AD-47: The window draws its own title bar

Date: 2026-11-30
Context: Zed draws its own title bar, with the window controls beside its own content, and the user asked for a window that looks like Zed (AD-46). The native Windows title bar keeps the system's colours, which do not follow the window's theme. `gpui` 0.2.2 hides it with `TitlebarOptions::appears_transparent` and lets an element answer the Windows hit test as the caption, minimize, maximize, or close area with `window_control_area` (`src/window.rs`, `WindowControlArea`).
Alternatives considered:
- Keep the native title bar: no code, but a second visual language at the top of the window and no build or name beside the controls.
- Draw our own and handle the buttons with clicks alone (`minimize_window`, `zoom_window`, `quit`): works without hit testing, but loses Windows' own behaviour for those buttons, such as restoring a maximized window, for which `gpui` 0.2.2 has no call.
Decision: `appears_transparent: true`. A 32 px bar shows the application's name and the build in the area marked `Drag`, which Windows moves, double-click maximizes, and snaps. Three 36 px buttons marked `Min`, `Max`, and `Close` draw the Segoe Fluent Icons glyphs at 10 px (the maximize glyph switching to restore when maximized), the sizes Zed uses on Windows (`crates/title_bar/src/platforms/platform_windows.rs`). `gpui` 0.2.2 answers Windows' hit test from the last pointer move it saw, so a press right after the pointer jumped can miss a button; minimize, maximize, and close therefore also act on GPUI's own click (`minimize_window`, `zoom_window`, `quit`) and stop Windows acting a second time, while restoring stays Windows' own. The close button turns red (`#E81120`, Zed's) on hover. A 4 px strip along the top, with no control area, keeps the top-edge resize while the window is not maximized. The bar is marked `occlude`, and the root tracks no focus, because a focusable element under the bar takes the press Windows needs.
Consequences: dragging, double-clicking, the edge resize, and the three buttons (maximize also restoring) were observed on 2026-12-01 (CA-34.2). Segoe Fluent Icons ships with Windows 11, the minimum supported system. Moving to a GPUI release that changes the hit-test API is part of the later GPUI upgrade decision (AD-39).
Status: active

## AD-48: The theme follows the Windows app mode, with no setting of its own

Date: 2026-11-30
Context: the user wants the window in light and dark, as Zed is (AD-46). `gpui` 0.2.2 reads the Windows app mode (`Window::appearance`, `App::window_appearance`) and calls an observer when it changes (`Context::observe_window_appearance`).
Alternatives considered:
- A light/dark switch inside the window: one more control and a setting to store, for a choice the user already makes in Windows.
- Dark only, as many developer tools ship first: half of what the user asked for.
Decision: the window starts in the theme of the Windows app mode and switches when it changes, through a `Theme` held as a GPUI global (`theme.rs`) that every view reads in `render`. There is no setting.
Consequences: RF-10.7 and CA-34.1. A setting to override the mode can come later without changing the views, since they already read one `Theme`.
Status: active

## AD-49: A feature's components come from the stored scan results, not from the list

Date: 2026-12-01
Context: 2,778 of the 7,402 features of build 26300.10075 are named by a number in Windows' own symbols (`Feature_1001620794__descriptor`), so their name says nothing. A scan already stores, for each symbol file it read, the features it found (AD-20, `%LOCALAPPDATA%\flagscope\results`, one `<pdb>_<guid+age>_<pdb>.txt` per symbol file). The saved and published lists hold only `Name: ID` lines.
Alternatives considered:
- Add the component to every line of the list format: works for imported and published lists too, but changes the format `published-lists` and `list-format-check` define, and every list already published.
- Read the descriptor's other fields: they are flags, not text, and reading them needs the binaries.
Decision: `flagscope-scanner` exposes `components(&ScanOptions)`, which reads every stored result and maps each feature ID to the sorted, distinct names of the symbol files (without `.pdb`) that hold it. The window reads it once at start, shows a selected row's first three components in the status bar with "and N more", copies them all from the row's menu, and adds to a non-empty search the features whose component contains the query, after the rows the name search found (RF-10.8). Chosen by the user on 2026-12-01.
Consequences: components show only on a machine that scanned; a list imported from mach2 or from `flagscope/feature-lists` shows none, and nothing marks that they are missing. Results are kept per symbol file, not per build, so results of an older build can add a component that held the feature then. Adding the component to the list format stays open as a later decision.
Status: active

