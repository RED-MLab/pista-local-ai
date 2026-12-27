//! Opens the window.

// Without this, Windows would open a black console window too.
#![cfg_attr(windows, windows_subsystem = "windows")]

use iced::{Settings, Size, window};
use pista_local_ai::{app::App, store::Store, theme};

fn main() -> iced::Result {
    // With bigger text the window doesn't grow as well, or it could be too big for a laptop.
    let zoom = Store::new(Store::default_dir()).zoom();
    let size = |width: f32, height: f32, at_least: f32| {
        Size::new(
            (width / zoom).max(width * at_least),
            (height / zoom).max(height * at_least),
        )
    };
    iced::application(App::start, App::update, App::view)
        .title(App::title)
        .theme(|_: &App| theme::theme())
        .scale_factor(App::zoom)
        .subscription(App::subscription)
        .settings(Settings {
            id: Some("pista-local-ai".to_owned()),
            fonts: theme::FONT_FILES.map(Into::into).to_vec(),
            default_font: theme::UI,
            default_text_size: 14.0.into(),
            ..Settings::default()
        })
        .window(window::Settings {
            size: size(1080.0, 720.0, 0.75),
            min_size: Some(size(820.0, 520.0, 0.8)),
            icon: icon(),
            // The desktop uses this to find the icon in assets/pista-local-ai.desktop.
            #[cfg(target_os = "linux")]
            platform_specific: window::settings::PlatformSpecific {
                application_id: "pista-local-ai".to_owned(),
                ..Default::default()
            },
            ..window::Settings::default()
        })
        // The app saves an unfinished reply and frees the RAM before it closes.
        .exit_on_close_request(false)
        .run()
}

/// The icon in the title bar and the taskbar.
fn icon() -> Option<window::Icon> {
    let png = include_bytes!("../assets/icons/pista-local-ai-256.png");
    let picture = image::load_from_memory(png).ok()?.into_rgba8();
    let (width, height) = picture.dimensions();
    window::icon::from_rgba(picture.into_raw(), width, height).ok()
}
