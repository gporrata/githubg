mod actions;
mod jira_card;
mod multi_state;
mod pull_request_card;
mod session;
mod shell;
mod styles;

use dioxus::desktop::tao::dpi::LogicalSize;
use dioxus::desktop::{Config, WindowBuilder, WindowCloseBehaviour};

use crate::platform;

pub fn launch() {
    let window = WindowBuilder::new()
        .with_title("githubg")
        .with_inner_size(LogicalSize::new(1180.0, 780.0))
        .with_min_inner_size(LogicalSize::new(960.0, 640.0));
    let close_behaviour = if cfg!(target_os = "macos") {
        WindowCloseBehaviour::WindowHides
    } else {
        WindowCloseBehaviour::WindowCloses
    };
    let mut config = Config::new()
        .with_window(window)
        .with_background_color(platform::startup_background())
        .with_exits_when_last_window_closes(!cfg!(target_os = "macos"))
        .with_close_behaviour(close_behaviour)
        .with_custom_head(format!("<style>{}</style>", styles::stylesheet()))
        .with_navigation_handler(|url| {
            let Ok(parsed) = url::Url::parse(url) else {
                return true;
            };
            if parsed.scheme() == "http" || parsed.scheme() == "https" {
                let _ = open::that(url);
                return false;
            }
            true
        });
    if let Ok(icon) = dioxus::desktop::icon_from_memory::<dioxus::desktop::tao::window::Icon>(
        include_bytes!("../../assets/icon-white.png"),
    ) {
        config = config.with_icon(icon);
    }
    dioxus::LaunchBuilder::new()
        .with_cfg(config)
        .launch(shell::render_app);
}
