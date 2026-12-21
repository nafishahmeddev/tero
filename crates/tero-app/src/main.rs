//! Tero: a lightweight, native SSH client.

// No console window behind the app in Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

mod activity;
mod app;
mod assist;
mod conversation;
mod design_lint;
mod icon;
mod keymap;
mod look;
mod net;
mod notify;
mod platform;
mod screen;
mod session;
mod shot;
mod workspace;

use iced::{Size, window};
use tero_ui::{fonts, tokens};

fn main() -> iced::Result {
    // `RUST_LOG=tero_core=debug,info` style filters, without a regex engine.
    let filter: tracing_subscriber::filter::Targets = std::env::var("RUST_LOG")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| "warn".parse().expect("static filter"));
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(filter)
        .init();

    // Before any text is shaped: our fonts loaded, and installed faces
    // the shaper cannot measure left out (see `fonts::measurable`).
    let dropped = fonts::install();
    if dropped > 0 {
        tracing::debug!(dropped, "installed fonts left out: no usable metrics");
    }
    // Dialogs appear without moving when the system asks for less motion.
    tero_ui::tokens::motion::set_reduced(platform::reduce_motion());
    let app = iced::application(app::App::boot, app::App::update, app::App::view)
        .title(app::App::title)
        .theme(app::App::theme)
        .subscription(app::App::subscription)
        .default_font(fonts::UI)
        .window(window::Settings {
            size: shot::window_size().unwrap_or(Size::new(
                tokens::layout::START_WINDOW_WIDTH,
                tokens::layout::START_WINDOW_HEIGHT,
            )),
            position: shot::window_position()
                .map_or(window::Position::Default, window::Position::Specific),
            min_size: Some(Size::new(
                tokens::layout::MIN_WINDOW_WIDTH,
                tokens::layout::MIN_WINDOW_HEIGHT,
            )),
            icon: icon::window_icon(),
            // Content runs under a transparent title bar; the app draws
            // its own band for the traffic lights (`layout::TITLEBAR_HEIGHT`).
            #[cfg(target_os = "macos")]
            platform_specific: window::settings::PlatformSpecific {
                title_hidden: true,
                titlebar_transparent: true,
                fullsize_content_view: true,
            },
            #[cfg(target_os = "linux")]
            platform_specific: window::settings::PlatformSpecific {
                application_id: "dev.tero.Tero".into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .antialiasing(true);
    app.run()
}
