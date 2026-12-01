//! The light and dark themes of the window (AD-46, AD-48).
//!
//! The colours start from Zed's "One Light" and "One Dark" themes
//! (`assets/themes/one/one.json` of zed-industries/zed), which carry this
//! notice:
//!
//! > Copyright (c) 2014 GitHub Inc.
//! >
//! > Permission is hereby granted, free of charge, to any person obtaining a
//! > copy of this software and associated documentation files (the
//! > "Software"), to deal in the Software without restriction, including
//! > without limitation the rights to use, copy, modify, merge, publish,
//! > distribute, sublicense, and/or sell copies of the Software, and to permit
//! > persons to whom the Software is furnished to do so, subject to the
//! > following conditions:
//! >
//! > The above copyright notice and this permission notice shall be included
//! > in all copies or substantial portions of the Software.
//! >
//! > THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
//! > OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
//! > MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN
//! > NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
//! > DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
//! > OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE
//! > USE OR OTHER DEALINGS IN THE SOFTWARE.
//!
//! Surfaces and decorative borders keep Zed's values. Every role drawn as text,
//! as a control's edge, or as the focus ring was moved in OKLCH lightness only,
//! keeping its hue, until it reaches WCAG 2.2 against every surface it sits on:
//! 4.5:1 for text, 3:1 for edges and the focus ring (`docs/04-quality.md`,
//! CA-34.6). Each such value notes Zed's original.

use gpui::{Global, Pixels, Rgba, WindowAppearance, px, rgb, rgba};

/// Text of controls, rows, and menus (Zed's `text_ui`).
pub const TEXT_UI: Pixels = px(14.);
/// Secondary text: IDs, counts, hints, the title bar's build (Zed's `text_ui_sm`).
pub const TEXT_SMALL: Pixels = px(12.);
/// Corners of buttons, fields, and rows (Zed's `rounded_sm`).
pub const RADIUS: Pixels = px(4.);
/// Corners of menus (Zed's popover `rounded_lg`).
pub const RADIUS_MENU: Pixels = px(8.);
/// Height of the title bar (Zed's title bar on Windows).
pub const TITLE_BAR_HEIGHT: Pixels = px(32.);
/// Width of each caption button (Zed's on Windows).
pub const CAPTION_BUTTON_WIDTH: Pixels = px(36.);
/// Height of the status bar.
pub const STATUS_BAR_HEIGHT: Pixels = px(28.);

/// Interface face. Zed ships IBM Plex Sans; Windows' own face needs no font
/// file in the repository (AD-46).
pub const UI_FONT: &str = "Segoe UI";
/// Monospaced face for feature IDs, installed with Windows 11.
pub const MONOSPACE: &str = "Cascadia Mono";
/// Glyphs of the caption buttons, as Windows 11 draws them.
pub const ICON_FONT: &str = "Segoe Fluent Icons";

/// The colour roles of one theme. Views read it with `cx.global::<Theme>()`.
#[derive(Clone)]
pub struct Theme {
    /// Behind everything; also the title and status bars.
    pub background: Rgba,
    /// The content: the list and the Changed by you rows (Zed's editor).
    pub surface: Rgba,
    /// Menus, the apply bar, and result lines.
    pub elevated_surface: Rgba,
    /// The panel of sections.
    pub panel: Rgba,
    pub title_bar: Rgba,
    pub status_bar: Rgba,
    /// Edges between areas (decorative).
    pub border: Rgba,
    /// Fainter edges between rows (decorative).
    pub border_variant: Rgba,
    /// Edge of a field or an outlined button: 3:1 on every surface.
    pub border_control: Rgba,
    /// The keyboard focus ring: 3:1 on every surface, the selection included.
    pub border_focused: Rgba,
    /// Fill of a field.
    pub element_background: Rgba,
    pub ghost_hover: Rgba,
    pub ghost_active: Rgba,
    /// The selected section, filter, row, and menu item.
    pub ghost_selected: Rgba,
    pub text: Rgba,
    pub text_muted: Rgba,
    pub text_placeholder: Rgba,
    /// The Undo action.
    pub text_accent: Rgba,
    /// Fill of the one primary action, Apply.
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_active: Rgba,
    pub text_on_accent: Rgba,
    /// The focus ring on the accent fill, where `border_focused` would vanish.
    pub focus_on_accent: Rgba,
    /// Dot of the Enabled state.
    pub state_enabled: Rgba,
    /// Dot of the Disabled state; grey, so red stays for errors only.
    pub state_disabled: Rgba,
    /// Ring of the Default state.
    pub state_default: Rgba,
    /// The "Was …" mark of a pending change (Zed's `modified`).
    pub pending_text: Rgba,
    pub pending_background: Rgba,
    pub error: Rgba,
    pub caret: Rgba,
    pub selection: Rgba,
    /// The minimize and maximize buttons on hover.
    pub caption_hover: Rgba,
    /// The close button on hover, as Zed and Windows draw it.
    pub close_hover: Rgba,
    pub text_on_close: Rgba,
}

impl Global for Theme {}

impl Theme {
    /// The theme of the Windows app mode (RF-10.7).
    pub fn for_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
        }
    }

    /// One Dark.
    pub fn dark() -> Self {
        Self {
            background: rgb(0x3B414D),
            surface: rgb(0x282C33),
            elevated_surface: rgb(0x2F343E),
            panel: rgb(0x2F343E),
            title_bar: rgb(0x3B414D),
            status_bar: rgb(0x3B414D),
            border: rgb(0x464B57),
            border_variant: rgb(0x363C46),
            // Zed's border, #464b57: 1.60:1.
            border_control: rgb(0x787E8B),
            // Zed's text.accent; its border.focused, #47679e, reaches 2.47:1.
            border_focused: rgb(0x74ADE8),
            element_background: rgb(0x2E343E),
            ghost_hover: rgb(0x363C46),
            ghost_active: rgb(0x454A56),
            ghost_selected: rgb(0x454A56),
            text: rgb(0xDCE0E5),
            // Zed's #a9afbc: 4.03:1 on the selection.
            text_muted: rgb(0xB4BAC7),
            // Zed's #878a98: 3.65:1.
            text_placeholder: rgb(0x999CAA),
            // Zed's #74ade8: 3.75:1 on the selection.
            text_accent: rgb(0x85BFFB),
            accent: rgb(0x74ADE8),
            accent_hover: rgb(0x8BBBEC),
            accent_active: rgb(0xA2C9F0),
            text_on_accent: rgb(0x282C33),
            focus_on_accent: rgb(0x282C33),
            state_enabled: rgb(0xA1C181),
            state_disabled: rgb(0xB4BAC7),
            state_default: rgb(0xB4BAC7),
            // Zed's modified, #dec184: 4.21:1 on its background over the selection.
            pending_text: rgb(0xE6C98B),
            pending_background: rgba(0xDEC1_841A),
            // Zed's #d07277: 3.78:1 on menus and bars.
            error: rgb(0xE18186),
            caret: rgb(0x74ADE8),
            selection: rgba(0x74AD_E83D),
            caption_hover: rgb(0x454A56),
            close_hover: rgb(0xE81120),
            text_on_close: rgb(0xFFFFFF),
        }
    }

    /// One Light.
    pub fn light() -> Self {
        Self {
            background: rgb(0xDCDCDD),
            surface: rgb(0xFAFAFA),
            elevated_surface: rgb(0xEBEBEC),
            panel: rgb(0xEBEBEC),
            title_bar: rgb(0xDCDCDD),
            status_bar: rgb(0xDCDCDD),
            border: rgb(0xC9C9CA),
            border_variant: rgb(0xDFDFE0),
            // Zed's border, #c9c9ca: 1.59:1.
            border_control: rgb(0x868687),
            // Zed's #7d82e8: 2.06:1 on the selection.
            border_focused: rgb(0x6264C7),
            element_background: rgb(0xEBEBEC),
            ghost_hover: rgb(0xDFDFE0),
            ghost_active: rgb(0xCACACA),
            ghost_selected: rgb(0xCACACA),
            text: rgb(0x242529),
            // Zed's #58585a: 4.33:1 on the selection.
            text_muted: rgb(0x545456),
            // Zed's #7e8086: 3.31:1.
            text_placeholder: rgb(0x67696F),
            // Zed's #5c78e2: 3.84:1.
            text_accent: rgb(0x364BB1),
            // Zed's #5c78e2: 4.01:1 under white text.
            accent: rgb(0x536ED7),
            accent_hover: rgb(0x4A63C4),
            accent_active: rgb(0x4258B0),
            text_on_accent: rgb(0xFFFFFF),
            focus_on_accent: rgb(0xFFFFFF),
            // Zed's created, #669f59: 1.92:1 on the selection.
            state_enabled: rgb(0x457C38),
            state_disabled: rgb(0x545456),
            state_default: rgb(0x545456),
            // Zed's modified, #a48819: 3.09:1.
            pending_text: rgb(0x846C07),
            pending_background: rgb(0xFAF2E6),
            // Zed's #d36151: 3.15:1.
            error: rgb(0xB44537),
            caret: rgb(0x5C78E2),
            selection: rgba(0x5C78_E23D),
            caption_hover: rgb(0xCACACA),
            close_hover: rgb(0xE81120),
            text_on_close: rgb(0xFFFFFF),
        }
    }
}
