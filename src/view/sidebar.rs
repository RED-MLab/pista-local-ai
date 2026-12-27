//! The left side: new chat, projects, chats and the profile.

use super::{icon_button, info, labelled, pista::hint, project_symbol};
use crate::{
    app::{App, Item, Message, Page, RENAME, SEARCH},
    buddy::helper::Hint,
    catalog::Shelf,
    prompt::shorten,
    store::{Chat, Project},
    system::SHORTCUT_KEY,
    theme::{self, Icon},
    widget::{popover, smooth},
};
use iced::{
    Center, Element, Fill, Right,
    widget::{
        Column, button, column, container, hover, image, mouse_area, row, scrollable, space, stack,
        text, text_input, tooltip,
    },
};
use std::sync::LazyLock;

static LOGO: LazyLock<image::Handle> = LazyLock::new(|| {
    let png = include_bytes!("../../assets/icons/logo-64.png");
    let logo = ::image::load_from_memory(png)
        .unwrap_or_default()
        .into_rgba8();
    image::Handle::from_rgba(logo.width(), logo.height(), logo.into_raw())
});

const WIDTH: f32 = 264.0;

pub fn view(app: &App) -> Element<'_, Message> {
    let top = row![
        image(LOGO.clone()).width(24).height(24),
        text("Pista Local AI").size(15).font(theme::BOLD),
        space().width(Fill),
        toggle(app),
    ]
    .spacing(9)
    .align_y(Center);
    let search = text_input("Search chats", &app.search)
        .id(SEARCH)
        .on_input(Message::Search)
        .icon(text_input::Icon {
            font: theme::ICONS,
            code_point: Icon::Search.char(),
            size: Some(13.0.into()),
            spacing: 9.0,
            side: text_input::Side::Left,
        })
        .size(14)
        .padding([8, 14])
        .style(theme::search);
    let new_chat = container(
        column![
            container(top).padding(iced::padding::left(10)),
            hint(
                app,
                labelled(Icon::Plus, "New chat")
                    .width(Fill)
                    .padding([10, 14])
                    .style(theme::outline)
                    .on_press(Message::NewChat),
                Hint::new("new_chat")
            ),
            hint(app, models_row(app), Hint::new("models")),
            hint(app, search, Hint::new("search")),
        ]
        .spacing(6),
    )
    .padding(iced::padding::all(12).bottom(8));

    let list = if app.search.trim().is_empty() {
        everything(app)
    } else {
        results(app)
    };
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
        .style(theme::filled(theme::sidebar(), 0.0))
        .into()
}

/// The projects, then the pinned chats and the others.
fn everything(app: &App) -> Column<'_, Message> {
    let title = row![
        hint(app, heading("Projects"), Hint::new("projects")),
        info(
            "A project keeps chats about one topic together. It can have its own instructions \
             and documents that all its chats know."
        ),
        space().width(Fill),
        super::tip(
            icon_button(Icon::FolderPlus).on_press(Message::NewProject),
            "New project".to_owned()
        ),
    ]
    .align_y(Center);
    let mut list = column![title].spacing(2);
    for project in &app.projects {
        list = list.push(project_row(app, project));
        if project.expanded {
            let mut chats = app.chats_in(Some(project.id)).peekable();
            if chats.peek().is_none() {
                list = list.push(note("No chats yet", 40));
            }
            for chat in chats {
                list = list.push(chat_row(app, chat, 24));
            }
        }
    }
    if app.projects.is_empty() {
        list = list.push(note(
            "Make a project for your studies, work or a hobby.",
            10,
        ));
    }

    let mut pinned = app.chats_in(None).filter(|c| c.pinned).peekable();
    if pinned.peek().is_some() {
        list = list.push(space().height(14)).push(heading("Pinned"));
        for chat in pinned {
            list = list.push(chat_row(app, chat, 27));
        }
    }
    list = list.push(space().height(14)).push(heading("Chats"));
    let mut chats = app.chats_in(None).filter(|c| !c.pinned).peekable();
    if chats.peek().is_none() {
        list = list.push(note("Your chats will appear here.", 10));
    }
    for chat in chats {
        list = list.push(chat_row(app, chat, 27));
    }
    list
}

/// The chats with the searched words in their title or in a message.
fn results(app: &App) -> Column<'_, Message> {
    let search = app.search.to_lowercase();
    let words: Vec<_> = search.split_whitespace().collect();
    let mut list = column![heading("Found")].spacing(2);
    let mut none = true;
    for chat in &app.chats {
        let title = chat.title.to_lowercase();
        if words.iter().all(|w| title.contains(w)) || app.found.contains(&chat.id) {
            none = false;
            list = list.push(plain_chat_row(app, chat, 27));
        }
    }
    if none {
        list = list.push(note("No chat has these words.", 10));
    }
    list
}

/// Hides the sidebar or brings it back.
pub fn toggle<'a>(app: &App) -> Element<'a, Message> {
    let button = tooltip(
        icon_button(Icon::Sidebar).on_press(Message::ToggleSidebar),
        container(text(format!("Sidebar  ·  {SHORTCUT_KEY} + B")).size(12))
            .padding([6, 10])
            .style(theme::floating),
        tooltip::Position::Bottom,
    )
    .gap(4);
    hint(app, button, Hint::new("sidebar"))
}

/// Opens the Models page. It also shows how far a download is.
fn models_row(app: &App) -> Element<'_, Message> {
    let progress = app
        .downloads
        .first()
        .map(|d| text(d.percent()).size(12).color(theme::muted()));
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
    container(text(label).size(12).font(theme::BOLD).color(theme::muted()))
        .padding([6, 10])
        .into()
}

fn note<'a>(label: &'a str, left: u32) -> Element<'a, Message> {
    container(text(label).size(12).color(theme::faint()))
        .padding(iced::padding::left(left).vertical(5).right(10))
        .into()
}

fn project_row<'a>(app: &'a App, project: &'a Project) -> Element<'a, Message> {
    let item = Item::Project(project.id);
    let arrow = if project.expanded {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let toggle = icon_button(arrow)
        .width(24)
        .height(24)
        .on_press(Message::ToggleProject(project.id));
    if let Some(field) = rename_field(app, item) {
        return row![toggle, field].spacing(2).align_y(Center).into();
    }
    let selected = app.page == Page::Project(project.id);
    let label = row![
        project_symbol(app, project, 14.0),
        text(shorten(&project.name, 22))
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
            sidebar_button(label, selected, Page::Project(project.id))
        )
    ]
    .spacing(2)
    .align_y(Center)
    .into()
}

fn chat_row<'a>(app: &'a App, chat: &'a Chat, max: usize) -> Element<'a, Message> {
    let indent = if chat.project.is_some() { 26 } else { 0 };
    container(plain_chat_row(app, chat, max))
        .padding(iced::padding::left(indent))
        .into()
}

fn plain_chat_row<'a>(app: &'a App, chat: &'a Chat, max: usize) -> Element<'a, Message> {
    let item = Item::Chat(chat.id);
    let field = rename_field(app, item);
    field.unwrap_or_else(|| {
        let page = Page::Chat(chat.id);
        let label = text(shorten(&chat.title, max))
            .size(14)
            .wrapping(text::Wrapping::None);
        let row = with_menu(app, item, sidebar_button(label, app.page == page, page));
        hint(app, row, Hint::new("chat_row"))
    })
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
    if let Item::Project(id) = item {
        items = items.push(
            labelled(Icon::Palette, "Change symbol")
                .width(Fill)
                .style(theme::ghost)
                .on_press(Message::AskSymbol(id)),
        );
    }
    if let Item::Chat(id) = item {
        let entry = |icon, label: &'static str, message| {
            labelled(icon, label)
                .width(Fill)
                .style(theme::ghost)
                .on_press(message)
        };
        let pinned = app.chat(id).is_some_and(|c| c.pinned);
        let in_project = app.chat(id).is_some_and(|c| c.project.is_some());
        items = items
            .push((!in_project).then(|| {
                let (icon, label) = if pinned {
                    (Icon::PinOff, "Unpin")
                } else {
                    (Icon::Pin, "Pin to the top")
                };
                entry(icon, label, Message::Pin(id))
            }))
            .push(entry(Icon::Copy, "Make a copy", Message::Duplicate(id)))
            .push(entry(Icon::Save, "Save as file", Message::Export(id)));
        let current = app.chat(id).and_then(|c| c.project);
        let mut places = column![];
        for project in app.projects.iter().filter(|g| Some(g.id) != current) {
            places = places.push(
                labelled(Icon::Folder, shorten(&project.name, 20))
                    .width(Fill)
                    .style(theme::ghost)
                    .on_press(Message::Move {
                        chat: id,
                        to: Some(project.id),
                    }),
            );
        }
        if current.is_some() {
            places = places.push(
                labelled(Icon::Close, "Take out of project")
                    .width(Fill)
                    .style(theme::ghost)
                    .on_press(Message::Move { chat: id, to: None }),
            );
        }
        if current.is_some() || !app.projects.is_empty() {
            items = items.push(heading("Move to")).push(
                container(smooth(scrollable(places).style(theme::scrollbar))).max_height(190),
            );
        }
    }
    items = items.push(
        labelled(Icon::Trash, "Delete")
            .width(Fill)
            .style(|t, s| button::Style {
                text_color: theme::red(),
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
            theme::white(),
        ),
        None => ("?".to_owned(), "Add your name".to_owned(), theme::muted()),
    };
    let picture: Element<'_, Message> = match app.photo() {
        Some(photo) => image(photo.clone()).width(32).height(32).into(),
        None => container(text(initial).size(14).font(theme::BOLD))
            .center(32)
            .style(theme::outlined(theme::hover(), theme::line(), 16.0))
            .into(),
    };
    // A click opens the settings with the name and the photo.
    let picture = mouse_area(picture)
        .on_press(Message::OpenSettings)
        .interaction(iced::mouse::Interaction::Pointer);
    container(
        row![
            hint(app, picture, Hint::new("set_photo")),
            container(
                text(label)
                    .size(14)
                    .color(color)
                    .wrapping(text::Wrapping::None)
            )
            .width(Fill)
            .clip(true),
            hint(
                app,
                super::tip_above(
                    icon_button(Icon::Help).on_press(Message::Open(Page::Guide)),
                    "Guide  ·  F1"
                ),
                Hint::new("guide")
            ),
            hint(
                app,
                super::tip_above(
                    icon_button(Icon::Settings).on_press(Message::OpenSettings),
                    format!("Settings  ·  {SHORTCUT_KEY} + ,")
                ),
                Hint::new("settings")
            ),
        ]
        .spacing(6)
        .align_y(Center),
    )
    .padding([12, 14])
    .into()
}
