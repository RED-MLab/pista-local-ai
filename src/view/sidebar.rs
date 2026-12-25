//! The left side: new chat, groups, chats and the profile.

use super::{icon_button, labelled};
use crate::{
    app::{App, Item, Message, Page, RENAME},
    catalog::Shelf,
    prompt::shorten,
    store::{Chat, Group},
    theme::{self, Icon},
    widget::{popover, smooth},
};
use iced::{
    Center, Element, Fill, Right,
    widget::{
        button, column, container, hover, row, scrollable, space, stack, text, text_input, tooltip,
    },
};

const WIDTH: f32 = 264.0;

pub fn view(app: &App) -> Element<'_, Message> {
    let top = row![
        container(text("Pista Local AI").size(15).font(theme::BOLD))
            .padding(iced::padding::left(14)),
        space().width(Fill),
        toggle(),
    ]
    .align_y(Center);
    let new_chat = container(
        column![
            top,
            labelled(Icon::Plus, "New chat")
                .width(Fill)
                .padding([10, 14])
                .style(theme::outline)
                .on_press(Message::NewChat),
            models_row(app),
        ]
        .spacing(8),
    )
    .padding(iced::padding::all(12).bottom(10));

    let groups_title = row![
        heading("Groups"),
        space().width(Fill),
        icon_button(Icon::FolderPlus).on_press(Message::NewGroup),
    ]
    .align_y(Center);

    let mut list = column![groups_title].spacing(2);
    for group in &app.groups {
        list = list.push(group_row(app, group));
        if group.expanded {
            let mut chats = app.chats_in(Some(group.id)).peekable();
            if chats.peek().is_none() {
                list = list.push(hint("No chats yet", 40));
            }
            for chat in chats {
                list = list.push(chat_row(app, chat, 24));
            }
        }
    }
    if app.groups.is_empty() {
        list = list.push(hint("Make a group to keep related chats together.", 10));
    }

    list = list.push(space().height(14)).push(heading("Chats"));
    let mut chats = app.chats_in(None).peekable();
    if chats.peek().is_none() {
        list = list.push(hint("Your chats will appear here.", 10));
    }
    for chat in chats {
        list = list.push(chat_row(app, chat, 27));
    }

    let list = smooth(
        scrollable(container(list).padding([4, 12]))
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(6)
                    .scroller_width(6)
                    .margin(2),
            ))
            .style(theme::scrollbar)
            .width(Fill)
            .height(Fill),
    );

    container(column![new_chat, list, profile(app)])
        .width(WIDTH)
        .height(Fill)
        .style(theme::filled(theme::SIDEBAR, 0.0))
        .into()
}

/// Hides the sidebar or brings it back.
pub fn toggle<'a>() -> Element<'a, Message> {
    tooltip(
        icon_button(Icon::Sidebar).on_press(Message::ToggleSidebar),
        container(text("Sidebar  ·  Ctrl + B").size(12))
            .padding([6, 10])
            .style(theme::floating),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .into()
}

/// Opens the Models page. It also shows how far a download is.
fn models_row(app: &App) -> Element<'_, Message> {
    let progress = app
        .downloads
        .first()
        .map(|d| text(d.percent()).size(12).color(theme::MUTED));
    let label = row![
        Icon::Models.size(14.0),
        text("Models").size(14),
        space().width(Fill)
    ]
    .push(progress)
    .spacing(9)
    .align_y(Center);
    button(label)
        .width(Fill)
        .padding([8, 14])
        .style(theme::sidebar_row(app.page == Page::Models))
        .on_press(Message::ShowModels(shelf(app)))
        .into()
}

/// The Models page opens with the models for the chat's mode.
fn shelf(app: &App) -> Shelf {
    match app.page {
        Page::Chat(id) => app.chat(id).map_or(app.draft.mode, |c| c.mode).into(),
        Page::Models => app.shelf,
        _ => app.draft.mode.into(),
    }
}

fn heading<'a>(label: &'a str) -> Element<'a, Message> {
    container(text(label).size(12).font(theme::BOLD).color(theme::MUTED))
        .padding([6, 10])
        .into()
}

fn hint<'a>(label: &'a str, left: u32) -> Element<'a, Message> {
    container(text(label).size(12).color(theme::FAINT))
        .padding(iced::padding::left(left).vertical(5).right(10))
        .into()
}

fn group_row<'a>(app: &'a App, group: &'a Group) -> Element<'a, Message> {
    let item = Item::Group(group.id);
    let arrow = if group.expanded {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let toggle = icon_button(arrow)
        .width(24)
        .height(24)
        .on_press(Message::ToggleGroup(group.id));
    if let Some(field) = rename_field(app, item) {
        return row![toggle, field].spacing(2).align_y(Center).into();
    }
    let selected = app.page == Page::Group(group.id);
    let label = row![
        Icon::Folder.size(14.0),
        text(shorten(&group.name, 22))
            .size(14)
            .wrapping(text::Wrapping::None)
    ]
    .spacing(8)
    .align_y(Center);
    row![
        toggle,
        with_menu(
            app,
            item,
            sidebar_button(label, selected, Page::Group(group.id))
        )
    ]
    .spacing(2)
    .align_y(Center)
    .into()
}

fn chat_row<'a>(app: &'a App, chat: &'a Chat, max: usize) -> Element<'a, Message> {
    let item = Item::Chat(chat.id);
    let field = rename_field(app, item);
    let content = field.unwrap_or_else(|| {
        let page = Page::Chat(chat.id);
        let label = text(shorten(&chat.title, max))
            .size(14)
            .wrapping(text::Wrapping::None);
        with_menu(app, item, sidebar_button(label, app.page == page, page))
    });
    let indent = if chat.group.is_some() { 26 } else { 0 };
    container(content)
        .padding(iced::padding::left(indent))
        .into()
}

fn sidebar_button<'a>(
    label: impl Into<Element<'a, Message>>,
    selected: bool,
    page: Page,
) -> Element<'a, Message> {
    button(container(label).clip(true))
        .width(Fill)
        .padding([7, 10])
        .style(theme::sidebar_row(selected))
        .on_press(Message::Open(page))
        .into()
}

/// The text box that replaces a name while it is changed.
fn rename_field<'a>(app: &'a App, item: Item) -> Option<Element<'a, Message>> {
    let (_, name) = app.renaming.as_ref().filter(|(i, _)| *i == item)?;
    Some(
        text_input("Name", name)
            .id(RENAME)
            .on_input(Message::RenameInput)
            .on_submit(Message::RenameDone)
            .size(14)
            .padding([6, 10])
            .style(theme::input)
            .into(),
    )
}

/// Adds a "…" button that shows up when the mouse is over the row.
fn with_menu<'a>(app: &'a App, item: Item, row: Element<'a, Message>) -> Element<'a, Message> {
    let open = app.menu == Some(item);
    let more = popover(
        icon_button(Icon::More)
            .width(26)
            .height(24)
            .style(theme::ghost)
            .on_press(Message::OpenMenu(item)),
        open.then(|| menu(app, item)),
        Message::CloseMenu,
    );
    let more = container(more)
        .align_x(Right)
        .align_y(Center)
        .width(Fill)
        .height(Fill)
        .padding(iced::padding::right(4));
    if open {
        stack![row, more].into()
    } else {
        hover(row, more)
    }
}

fn menu<'a>(app: &'a App, item: Item) -> Element<'a, Message> {
    let mut items = column![
        labelled(Icon::Pencil, "Rename")
            .width(Fill)
            .style(theme::ghost)
            .on_press(Message::Rename(item))
    ];
    if let Item::Chat(id) = item {
        let current = app.chat(id).and_then(|c| c.group);
        let mut places = column![];
        for group in app.groups.iter().filter(|g| Some(g.id) != current) {
            places = places.push(
                labelled(Icon::Folder, shorten(&group.name, 20))
                    .width(Fill)
                    .style(theme::ghost)
                    .on_press(Message::Move {
                        chat: id,
                        to: Some(group.id),
                    }),
            );
        }
        if current.is_some() {
            places = places.push(
                labelled(Icon::Close, "Take out of group")
                    .width(Fill)
                    .style(theme::ghost)
                    .on_press(Message::Move { chat: id, to: None }),
            );
        }
        if current.is_some() || !app.groups.is_empty() {
            items = items.push(heading("Move to")).push(
                container(smooth(scrollable(places).style(theme::scrollbar))).max_height(190),
            );
        }
    }
    items = items.push(
        labelled(Icon::Trash, "Delete")
            .width(Fill)
            .style(|t, s| button::Style {
                text_color: theme::RED,
                ..theme::ghost(t, s)
            })
            .on_press(Message::AskDelete(item)),
    );
    container(items)
        .width(200)
        .padding(6)
        .style(theme::floating)
        .into()
}

fn profile(app: &App) -> Element<'_, Message> {
    let name = app.settings.name.as_str();
    let (initial, label, color) = match name.chars().next() {
        Some(c) => (
            c.to_uppercase().to_string(),
            shorten(name, 20),
            theme::WHITE,
        ),
        None => ("?".to_owned(), "Add your name".to_owned(), theme::MUTED),
    };
    let picture = container(text(initial).size(14).font(theme::BOLD))
        .center(32)
        .style(theme::outlined(theme::HOVER, theme::LINE, 16.0));
    container(
        row![
            picture,
            container(
                text(label)
                    .size(14)
                    .color(color)
                    .wrapping(text::Wrapping::None)
            )
            .width(Fill)
            .clip(true),
            icon_button(Icon::Settings).on_press(Message::OpenSettings),
        ]
        .spacing(10)
        .align_y(Center),
    )
    .padding([12, 14])
    .into()
}
