#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::{
    AppContext as _, Bounds, WindowBounds, WindowOptions,
    component::{ThemeMode, TitleBar},
    px, size,
};

use ophan_app::app::OphanApp;
use ophan_app::shared::styles::theme::apply_ophan_theme;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            apply_ophan_theme(ThemeMode::Dark, None, cx);

            let bounds = Bounds::centered(None, size(px(1380.0), px(880.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(924.0), px(560.0))),
                ..TitleBar::window_options()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| OphanApp::new(window, cx))
            })
            .expect("failed to open Ophan window");
        });
}
