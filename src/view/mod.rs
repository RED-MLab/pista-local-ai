//! What the app looks like.

mod chat;
mod dialog;
mod models;
mod sidebar;

use crate::{
    app::{App, Message},
    theme::{self, Icon},
};
use iced::{
    Center, Element, Fill,
    widget::{button, container, row, text},
};

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        let page = row![sidebar::view(self), chat::view(self)];
        iced::widget::stack![page]
            .push(self.dialog.as_ref().map(|d| dialog::view(self, d)))
            .into()
    }
}

/// A button with an icon and a label.
fn labelled<'a>(icon: Icon, label: impl text::IntoFragment<'a>) -> button::Button<'a, Message> {
    button(
        row![icon.size(14.0), text(label).size(14)]
            .spacing(9)
            .align_y(Center),
    )
    .padding([8, 12])
}

/// A small square button with only an icon.
fn icon_button<'a>(icon: Icon) -> button::Button<'a, Message> {
    button(container(icon.size(14.0)).center(Fill))
        .padding(0)
        .width(28)
        .height(28)
        .style(theme::ghost_muted)
}
