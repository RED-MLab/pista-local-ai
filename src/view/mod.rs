//! What the app looks like.

mod chat;
mod dialog;
mod guide;
mod models;
mod pista;
mod sidebar;

use crate::{
    app::{App, Message},
    look,
    store::Project,
    theme::{self, Icon},
};
use iced::{
    Center, Element, Fill,
    widget::{button, center, container, image, row, rule, space, text, tooltip},
};

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        // Something is always in the sidebar's place, so that the page next to it stays the same
        // widget and keeps its focus and scroll position.
        let sidebar: Element<'_, Message> = if self.settings.sidebar_hidden {
            space().into()
        } else {
            row![sidebar::view(self), rule::vertical(1).style(theme::divider)].into()
        };
        let page = row![sidebar, chat::view(self)];
        let drop = self.hovering.then(|| {
            center(
                container(
                    row![
                        Icon::Attach.size(18.0),
                        text("Drop your files here").size(18).font(theme::BOLD)
                    ]
                    .spacing(12)
                    .align_y(Center),
                )
                .padding([22, 34])
                .style(theme::outlined(theme::panel(), theme::accent(), 16.0)),
            )
            .style(theme::filled(iced::Color::BLACK.scale_alpha(0.6), 0.0))
        });
        // There is always something behind and above the page, so that it stays the same widget.
        let background: Element<'_, Message> = match &self.background {
            Some(picture) => image(picture.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(Fill)
                .height(Fill)
                .into(),
            None => space().into(),
        };
        iced::widget::stack![background, page]
            .push(drop)
            .push(self.dialog.as_ref().map(|d| dialog::view(self, d)))
            .push(pista::corner(self))
            .width(Fill)
            .height(Fill)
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

/// The symbol of a project: a picture, or a letter of the icon font.
fn project_symbol<'a>(app: &App, project: &Project, size: f32) -> Element<'a, Message> {
    let picture = project.picture.as_ref().and_then(|p| app.pictures.get(p));
    match picture {
        Some(picture) => image(picture.clone())
            .width(size + 4.0)
            .height(size + 4.0)
            .into(),
        None => text(look::symbol(project.symbol.as_deref()))
            .font(theme::ICONS)
            .size(size)
            .line_height(1.0)
            .into(),
    }
}

/// Shows an explanation while the mouse is over `content`.
fn tip<'a>(content: impl Into<Element<'a, Message>>, words: String) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(words).size(12).line_height(1.4))
            .max_width(300)
            .padding([8, 12])
            .style(theme::floating),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .into()
}

/// A small (i) that explains something when the mouse is over it.
fn info<'a>(words: &str) -> Element<'a, Message> {
    let icon = container(Icon::Info.size(13.0).color(theme::muted())).padding(4);
    tip(icon, words.to_owned())
}

/// The same for buttons at the bottom of the window.
fn tip_above<'a>(
    content: impl Into<Element<'a, Message>>,
    words: impl text::IntoFragment<'a>,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(words).size(12))
            .padding([6, 10])
            .style(theme::floating),
        tooltip::Position::Top,
    )
    .gap(4)
    .into()
}
