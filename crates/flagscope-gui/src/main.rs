//! `flagscope-gui`: the desktop window of flagscope (RF-10, AD-46).

#![windows_subsystem = "windows"]

mod app;
mod i18n;
mod text_input;
mod theme;

use gpui::{
    App, Application, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, prelude::*,
    px, size,
};

/// Keyboard actions of the window.
mod keys {
    // The `actions!` macro generates the action types without documentation.
    #![allow(missing_docs)]
    gpui::actions!(flagscope, [FocusNext, FocusPrevious]);
}
use keys::{FocusNext, FocusPrevious};

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.set_global(theme::Theme::for_appearance(cx.window_appearance()));
        cx.bind_keys(text_input::bindings());
        cx.bind_keys([
            KeyBinding::new("tab", FocusNext, None),
            KeyBinding::new("shift-tab", FocusPrevious, None),
        ]);
        let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // Fits a 1080p screen at 200 % scaling (960 by 540); cut names are
                // read whole in the status bar (CA-34.5).
                window_min_size: Some(size(px(760.), px(480.))),
                // The window draws its own title bar (AD-47).
                titlebar: Some(TitlebarOptions {
                    title: Some("flagscope".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| app::FlagscopeApp::new(window, cx)),
        );
        if opened.is_ok() {
            cx.activate(true);
        } else {
            cx.quit();
        }
    });
}
