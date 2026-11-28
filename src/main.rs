#![windows_subsystem = "windows"]

mod api;
mod app;
mod models;
mod storage;
mod theme;
mod ui;

use app::AppView;
use gpui_kit::*;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            // Required before any GPUI Component feature is used.
            gpui_kit::init(cx);
            theme::install(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(
                    None,
                    size(px(900.), px(700.)),
                    cx,
                )),
                titlebar: Some(TitlebarOptions {
                    title: Some("VirusTotal Desktop".into()),
                    ..Default::default()
                }),
                is_resizable: true,
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| AppView::new(window, cx))
            })
            .expect("Failed to open the main window");
        });
}
