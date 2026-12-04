mod api_client;
mod app;
mod components;
mod theme;
mod views;

use app::UnifiedWorkerApp;
use gpui::{
    App, Application, Bounds, KeyBinding, WindowBounds, WindowOptions, actions, prelude::*, px,
    size,
};
use uw_shared::DEFAULT_SERVER_URL;

actions!(unified_worker, [Quit]);

fn main() {
    let server_url =
        std::env::var("UNIFIED_WORKER_URL").unwrap_or_else(|_| DEFAULT_SERVER_URL.to_string());

    Application::new().run(move |cx: &mut App| {
        theme::init_fonts(cx);

        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.bind_keys([
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("ctrl-q", Quit, None),
        ]);

        let bounds = Bounds::centered(None, size(px(1440.0), px(880.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("Unified Worker".into()),
                ..Default::default()
            }),
            ..Default::default()
        };

        let url = server_url.clone();
        cx.open_window(options, |_, cx| cx.new(|cx| UnifiedWorkerApp::new(cx, url)))
            .expect("failed to open Unified Worker GPUI window");
        cx.activate(true);
    });
}
