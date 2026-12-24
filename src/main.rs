use iced::{Settings, Size, window};
use local_chat::{app::App, theme};

fn main() -> iced::Result {
    iced::application(App::start, App::update, App::view)
        .title(App::title)
        .theme(|_: &App| theme::theme())
        .subscription(App::subscription)
        .settings(Settings {
            id: Some("local-chat".to_owned()),
            fonts: theme::FONT_FILES.map(Into::into).to_vec(),
            default_font: theme::UI,
            default_text_size: 14.0.into(),
            ..Settings::default()
        })
        .window(window::Settings {
            size: Size::new(1080.0, 720.0),
            min_size: Some(Size::new(820.0, 520.0)),
            // The desktop uses this to find the icon in assets/local-chat.desktop.
            platform_specific: window::settings::PlatformSpecific {
                application_id: "local-chat".to_owned(),
                ..Default::default()
            },
            ..window::Settings::default()
        })
        // The app saves an unfinished reply and frees the RAM before it closes.
        .exit_on_close_request(false)
        .run()
}
