//! Colours, fonts and widget styles. Orange is only ever used for thin outlines.

use crate::system::Fit;
use iced::{
    Background, Border, Color, Font, Shadow, Theme,
    border::Radius,
    font::Weight,
    overlay::menu,
    theme::Palette,
    widget::{
        button, container, pick_list, progress_bar, rule, scrollable, text, text_editor, text_input,
    },
};

pub const BLACK: Color = Color::from_rgb8(0x0c, 0x0c, 0x0d);
pub const SIDEBAR: Color = Color::from_rgb8(0x14, 0x14, 0x16);
pub const PANEL: Color = Color::from_rgb8(0x1d, 0x1d, 0x20);
pub const HOVER: Color = Color::from_rgb8(0x27, 0x27, 0x2b);
pub const LINE: Color = Color::from_rgb8(0x2f, 0x2f, 0x34);
pub const WHITE: Color = Color::from_rgb8(0xf2, 0xf2, 0xf2);
pub const LIGHT: Color = Color::from_rgb8(0xc9, 0xc9, 0xcd);
pub const MUTED: Color = Color::from_rgb8(0x93, 0x93, 0x9b);
pub const FAINT: Color = Color::from_rgb8(0x5c, 0x5c, 0x64);
pub const RED: Color = Color::from_rgb8(0xe5, 0x73, 0x73);
pub const ORANGE: Color = Color::from_rgb8(0xf0, 0x8c, 0x3a);

pub const UI: Font = Font::with_name("Inter");
pub const BOLD: Font = Font {
    weight: Weight::Semibold,
    ..UI
};
pub const MONO: Font = Font::with_name("JetBrains Mono");
pub const ICONS: Font = Font::with_name("lucide");

pub const FONT_FILES: [&[u8]; 5] = [
    include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../assets/fonts/Inter-Italic.ttf"),
    include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/icons.ttf"),
];

/// Icons from Lucide, kept in `assets/fonts/icons.ttf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Plus = 0xe13d,
    Folder = 0xe0d7,
    FolderPlus = 0xe0d9,
    Pencil = 0xe1f9,
    Trash = 0xe18e,
    More = 0xe0b6,
    Settings = 0xe154,
    Copy = 0xe09e,
    Check = 0xe06c,
    ChevronRight = 0xe06f,
    ChevronDown = 0xe06d,
    ArrowUp = 0xe04a,
    ArrowDown = 0xe042,
    Stop = 0xe167,
    Close = 0xe1b2,
    Chat = 0xe117,
    Warning = 0xe193,
    Lock = 0xe10b,
    Code = 0xe206,
    Education = 0xe234,
    Models = 0xe061,
    Download = 0xe0b2,
    Sidebar = 0xe12a,
    Info = 0xe0f9,
    Help = 0xe082,
    Attach = 0xe12d,
    Image = 0xe0f6,
    File = 0xe0cc,
    Search = 0xe151,
    Pin = 0xe259,
    PinOff = 0xe2b6,
    Again = 0xe145,
    Cpu = 0xe0a9,
    Ram = 0xe445,
    Gpu = 0xe66a,
    Disk = 0xe0ed,
    Save = 0xe318,
    Idea = 0xe1c2,
    Brain = 0xe3c6,
    Link = 0xe0b9,
}

impl Icon {
    pub fn char(self) -> char {
        char::from_u32(self as u32).unwrap_or(' ')
    }

    pub fn size<'a>(self, size: f32) -> text::Text<'a> {
        text(self.char()).font(ICONS).size(size).line_height(1.0)
    }
}

pub fn theme() -> Theme {
    Theme::custom(
        "pista-local-ai",
        Palette {
            background: BLACK,
            text: WHITE,
            primary: LIGHT,
            success: LIGHT,
            warning: RED,
            danger: RED,
        },
    )
}

fn border(color: Color, radius: impl Into<Radius>) -> Border {
    Border {
        color,
        width: 1.0,
        radius: radius.into(),
    }
}

fn no_border(radius: impl Into<Radius>) -> Border {
    Border {
        radius: radius.into(),
        ..Border::default()
    }
}

/// A plain box with rounded corners.
pub fn filled(color: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        border: no_border(radius),
        ..container::Style::default()
    }
}

pub fn outlined(fill: Color, line: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(fill.into()),
        border: border(line, radius),
        ..container::Style::default()
    }
}

/// Menus and dialogs that float above the page.
pub fn floating(_: &Theme) -> container::Style {
    container::Style {
        background: Some(PANEL.into()),
        border: border(LINE, 12.0),
        ..container::Style::default()
    }
}

fn button_style(fill: Option<Color>, text: Color, border: Border) -> button::Style {
    button::Style {
        background: fill.map(Background::from),
        text_color: text,
        border,
        ..button::Style::default()
    }
}

/// A button that only shows its shape when the mouse is over it.
pub fn ghost(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered | button::Status::Pressed => {
            button_style(Some(HOVER), WHITE, no_border(8.0))
        }
        button::Status::Active => button_style(None, LIGHT, no_border(8.0)),
        button::Status::Disabled => button_style(None, FAINT, no_border(8.0)),
    }
}

pub fn ghost_muted(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = ghost(theme, status);
    if status == button::Status::Active {
        style.text_color = MUTED;
    }
    style
}

/// A line in the sidebar. The open one gets a thin orange outline.
pub fn sidebar_row(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let fill = (selected || hovered).then_some(PANEL);
        let line = if selected { ORANGE } else { Color::TRANSPARENT };
        button_style(
            fill,
            if selected { WHITE } else { LIGHT },
            border(line, 10.0),
        )
    }
}

/// A line that can be opened, inside a box.
pub fn row(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = ghost(theme, status);
    style.border.radius = 14.0.into();
    style
}

/// One of a few buttons next to each other. The picked one has a thin orange outline.
pub fn choice(picked: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let mut style = outline(theme, status);
        if picked {
            style.border.color = ORANGE;
        }
        style
    }
}

/// A normal button with a grey outline.
pub fn outline(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered | button::Status::Pressed => {
            button_style(Some(HOVER), WHITE, border(FAINT, 10.0))
        }
        button::Status::Active => button_style(Some(PANEL), WHITE, border(LINE, 10.0)),
        button::Status::Disabled => button_style(Some(PANEL), FAINT, border(LINE, 10.0)),
    }
}

pub fn danger(theme: &Theme, status: button::Status) -> button::Style {
    button::Style {
        text_color: RED,
        ..outline(theme, status)
    }
}

/// The round send button, with an orange outline.
pub fn send(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered | button::Status::Pressed => {
            button_style(Some(LINE), WHITE, border(ORANGE, 18.0))
        }
        button::Status::Active => button_style(Some(HOVER), WHITE, border(ORANGE, 18.0)),
        button::Status::Disabled => {
            button_style(Some(PANEL), FAINT, border(ORANGE.scale_alpha(0.35), 18.0))
        }
    }
}

pub fn input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: PANEL.into(),
        border: border(if focused { ORANGE } else { LINE }, 10.0),
        icon: MUTED,
        placeholder: FAINT,
        value: WHITE,
        selection: FAINT,
    }
}

/// The search box in the sidebar, which stays in the background until it is used.
pub fn search(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let mut style = input(theme, status);
    if matches!(status, text_input::Status::Active) {
        style.background = Color::TRANSPARENT.into();
        style.border.color = HOVER;
    }
    style.placeholder = MUTED;
    style
}

pub fn editor(_: &Theme, status: text_editor::Status) -> text_editor::Style {
    let focused = matches!(status, text_editor::Status::Focused { .. });
    text_editor::Style {
        background: PANEL.into(),
        border: border(if focused { ORANGE } else { LINE }, 22.0),
        placeholder: MUTED,
        value: WHITE,
        selection: FAINT,
    }
}

pub fn dropdown(_: &Theme, status: pick_list::Status) -> pick_list::Style {
    let active = !matches!(status, pick_list::Status::Active);
    pick_list::Style {
        text_color: if active { WHITE } else { LIGHT },
        placeholder_color: MUTED,
        handle_color: MUTED,
        background: if active { HOVER } else { PANEL }.into(),
        border: border(LINE, 10.0),
    }
}

/// The pickers below the input. They stay in the background until the mouse is over them.
pub fn picker(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let mut style = dropdown(theme, status);
    if status == pick_list::Status::Active {
        style.background = Color::TRANSPARENT.into();
        style.border.color = HOVER;
    }
    style
}

pub fn dropdown_menu(_: &Theme) -> menu::Style {
    menu::Style {
        background: PANEL.into(),
        border: border(LINE, 10.0),
        text_color: LIGHT,
        selected_text_color: WHITE,
        selected_background: HOVER.into(),
        shadow: Shadow::default(),
    }
}

pub fn dropdown_arrow() -> pick_list::Handle<Font> {
    pick_list::Handle::Static(pick_list::Icon {
        font: ICONS,
        code_point: Icon::ChevronDown.char(),
        size: Some(12.0.into()),
        line_height: text::LineHeight::default(),
        shaping: text::Shaping::Basic,
    })
}

/// How well a model suits this computer, as a small label.
pub fn badge(fit: Fit) -> impl Fn(&Theme) -> container::Style {
    let (text, line) = match fit {
        Fit::Fast => (WHITE, ORANGE),
        Fit::Good => (WHITE, FAINT),
        Fit::Slow => (MUTED, LINE),
        Fit::Tight(_) | Fit::TooBig => (RED, RED.scale_alpha(0.4)),
    };
    move |theme| container::Style {
        text_color: Some(text),
        ..outlined(Color::TRANSPARENT, line, 9.0)(theme)
    }
}

/// A soft line between two areas.
pub fn divider(_: &Theme) -> rule::Style {
    rule::Style {
        color: HOVER,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

/// A thin, light bar.
pub fn progress(_: &Theme) -> progress_bar::Style {
    progress_bar::Style {
        background: LINE.into(),
        bar: LIGHT.into(),
        border: no_border(3.0),
    }
}

/// A switch below the input. It has an orange outline while it is on.
pub fn toggle(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let mut style = ghost_muted(theme, status);
        style.border = border(if on { ORANGE } else { HOVER }, 10.0);
        if on {
            style.text_color = WHITE;
        }
        style
    }
}

/// A box for longer text, like the instructions of a project.
pub fn text_box(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let mut style = editor(theme, status);
    style.border.radius = 12.0.into();
    style.placeholder = FAINT;
    style
}

/// Text that can be clicked, underlined in orange when the mouse is over it.
pub fn link(_: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let line = if hovered { ORANGE } else { LINE };
    button_style(None, if hovered { WHITE } else { LIGHT }, border(line, 9.0))
}

/// Thin scrollbars that only stand out while they are used.
pub fn scrollbar(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let color = match status {
        scrollable::Status::Active { .. } => LINE,
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => FAINT,
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: color.into(),
            border: no_border(4.0),
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        ..scrollable::default(theme, status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fonts for web pages (WOFF2) are skipped without an error, and other fonts of the computer
    /// are used instead.
    #[test]
    fn fonts_have_a_format_that_can_be_read() {
        for font in FONT_FILES {
            assert!(
                font.starts_with(&[0, 1, 0, 0]),
                "{:?}",
                String::from_utf8_lossy(&font[..4])
            );
        }
    }
}
