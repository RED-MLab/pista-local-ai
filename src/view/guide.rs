//! The guide: a list of topics on the left and the open one next to it.

use super::{chat, labelled};
use crate::{
    app::{App, Message, Page, Tab},
    catalog::Shelf,
    theme::{self, Icon},
};
use iced::{
    Element, Fill,
    widget::{Column, button, column, container, row, space, text},
};

pub fn view(app: &App) -> Element<'_, Message> {
    let guide = &app.guide;
    let topics = guide.sections.iter().enumerate().map(|(i, section)| {
        button(text(section.title).size(13))
            .width(Fill)
            .padding([7, 12])
            .style(theme::sidebar_row(i == guide.current))
            .on_press(Message::GuideSection(i))
            .into()
    });
    let topics = Column::with_children(topics).spacing(2).width(190);
    let Some(section) = guide.sections.get(guide.current) else {
        return space().into();
    };
    let next = guide.sections.get(guide.current + 1).map(|next| {
        labelled(Icon::ChevronRight, format!("Next: {}", next.title))
            .style(theme::outline)
            .on_press(Message::GuideSection(guide.current + 1))
    });
    let actions = match section.title {
        "First steps" | "Choose a model" => Some(
            labelled(Icon::Models, "Open Models")
                .style(theme::choice(true))
                .on_press(Message::ShowModels(Shelf::Chat)),
        ),
        "Pictures" => Some(
            labelled(Icon::Image, "Models that can see")
                .style(theme::choice(true))
                .on_press(Message::ShowModels(Shelf::Vision)),
        ),
        "Write good messages" => Some(
            labelled(Icon::Plus, "New chat")
                .style(theme::choice(true))
                .on_press(Message::Open(Page::New)),
        ),
        "Make it yours" => Some(
            labelled(Icon::Palette, "Change the look")
                .style(theme::choice(true))
                .on_press(Message::OpenSettingsAt(Tab::Look)),
        ),
        "Pista and the worker" => Some(
            labelled(Icon::Settings, "Settings for them")
                .style(theme::choice(true))
                .on_press(Message::OpenSettingsAt(Tab::Pista)),
        ),
        _ => None,
    };
    let content = column![
        text(section.title).size(24).font(theme::BOLD),
        chat::markdown_view(&section.text, 15),
        row![].push(actions).push(next).spacing(8),
    ]
    .spacing(20)
    .width(Fill);
    let page = row![
        topics,
        container(content)
            .padding(iced::padding::left(28))
            .width(Fill)
    ];
    chat::quiet_scroll(
        container(container(page).max_width(860))
            .center_x(Fill)
            .padding(iced::padding::horizontal(24).bottom(32))
            .into(),
    )
}
