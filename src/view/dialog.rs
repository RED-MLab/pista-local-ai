//! Dialogs that cover the page: delete and settings.

use super::{icon_button, info, labelled};
use crate::{
    app::{App, Context, Dialog, Item, Message, Minutes, SETTINGS_NAME},
    ollama::{Model, bytes, short_name},
    prompt::{Mode, Tone, shorten},
    store::{Creativity, Settings, Width},
    theme::{self, Icon},
    widget::smooth,
};
use iced::{
    Center, Color, Element, Fill,
    widget::{
        button, center, column, container, mouse_area, opaque, pick_list, row, scrollable, space,
        text, text_input,
    },
};
use std::fmt::Display;

pub fn view<'a>(app: &'a App, dialog: &'a Dialog) -> Element<'a, Message> {
    let content = match dialog {
        Dialog::Delete(item) => delete(app, *item),
        Dialog::DeleteModel(model) => delete_model(model),
        Dialog::Quit => quit(),
        Dialog::Settings { settings, new_tone } => edit_settings(settings, new_tone),
    };
    let card = opaque(
        container(content)
            .padding(24)
            .max_height(660)
            .style(theme::floating),
    );
    opaque(
        mouse_area(
            center(card)
                .padding(24)
                .style(theme::filled(Color::BLACK.scale_alpha(0.6), 0.0)),
        )
        .on_press(Message::CloseDialog),
    )
}

fn title<'a>(label: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(label).size(18).font(theme::BOLD)
}

fn action(label: &str) -> button::Button<'_, Message> {
    button(text(label).size(14))
        .padding([8, 16])
        .style(theme::outline)
}

fn delete<'a>(app: &'a App, item: Item) -> Element<'a, Message> {
    let name = shorten(app.name(item).unwrap_or_default(), 40);
    let cancel = action("Cancel").on_press(Message::CloseDialog);
    let delete = |label, with_chats| {
        action(label)
            .style(theme::danger)
            .on_press(Message::Delete { item, with_chats })
    };
    let chats = match item {
        Item::Chat(_) => 0,
        Item::Project(id) => app.chats_in(Some(id)).count(),
    };
    let (heading, body, buttons) = match item {
        Item::Chat(_) => (
            "Delete this chat?",
            format!("“{name}” will be deleted for good."),
            row![cancel, delete("Delete", true)],
        ),
        Item::Project(_) if chats == 0 => (
            "Delete this project?",
            format!("“{name}” has no chats in it. Its instructions and documents will be deleted."),
            row![cancel, delete("Delete", false)],
        ),
        Item::Project(_) => (
            "Delete this project?",
            format!(
                "“{name}” has {chats} chat{}. You can keep {} in the main list. The project's \
                 instructions and documents will be deleted.",
                if chats == 1 { "" } else { "s" },
                if chats == 1 { "it" } else { "them" },
            ),
            row![
                cancel,
                action("Keep the chats").on_press(Message::Delete {
                    item,
                    with_chats: false
                }),
                delete("Delete everything", true),
            ],
        ),
    };
    column![
        title(heading),
        text(body).size(14).color(theme::LIGHT),
        row![space().width(Fill), buttons.spacing(8)],
    ]
    .spacing(16)
    .width(440)
    .into()
}

fn question<'a>(
    heading: &'a str,
    body: String,
    cancel: &'a str,
    go_on: &'a str,
    message: Message,
) -> Element<'a, Message> {
    column![
        title(heading),
        text(body).size(14).color(theme::LIGHT),
        row![
            space().width(Fill),
            action(cancel).on_press(Message::CloseDialog),
            action(go_on).style(theme::danger).on_press(message),
        ]
        .spacing(8),
    ]
    .spacing(16)
    .width(440)
    .into()
}

fn delete_model(model: &Model) -> Element<'_, Message> {
    question(
        "Delete this model?",
        format!(
            "{} will be deleted from this computer. This frees {}. Your chats stay, and you can \
             install the model again later.",
            short_name(&model.name),
            bytes(model.size)
        ),
        "Cancel",
        "Delete",
        Message::DeleteModel(model.name.clone()),
    )
}

fn quit<'a>() -> Element<'a, Message> {
    question(
        "Stop the download?",
        "A model is still downloading. If you close the app now, the download stops and may \
         have to start again."
            .to_owned(),
        "Keep downloading",
        "Close the app",
        Message::Quit,
    )
}

fn edit_settings<'a>(settings: &'a Settings, new_tone: &'a str) -> Element<'a, Message> {
    let header = row![
        title("Settings"),
        space().width(Fill),
        icon_button(Icon::Close).on_press(Message::CloseDialog),
    ]
    .align_y(Center);

    let name = text_input("Your name", &settings.name)
        .id(SETTINGS_NAME)
        .on_input(Message::SettingsName)
        .on_submit(Message::SaveSettings)
        .padding([10, 12])
        .style(theme::input);

    let tones: Vec<Tone> = Tone::built_in()
        .chain(settings.custom_tones.iter().cloned())
        .collect();

    let add = row![
        text_input("Write your own, like: calm and a little funny", new_tone)
            .on_input(Message::SettingsNewTone)
            .on_submit(Message::SettingsAddTone)
            .padding([10, 12])
            .style(theme::input),
        labelled(Icon::Plus, "Add")
            .style(theme::outline)
            .on_press_maybe((!new_tone.trim().is_empty()).then_some(Message::SettingsAddTone)),
    ]
    .spacing(8)
    .align_y(Center);

    let mut own = column![].spacing(4);
    for tone in &settings.custom_tones {
        own = own.push(
            container(
                row![
                    container(text(&tone.0).size(13).color(theme::LIGHT)).width(Fill),
                    icon_button(Icon::Trash).on_press(Message::SettingsRemoveTone(tone.clone())),
                ]
                .spacing(8)
                .align_y(Center),
            )
            .padding(iced::padding::all(4).left(12))
            .style(theme::filled(theme::HOVER, 8.0)),
        );
    }

    let fields = column![
        field("Your name", "The model calls you by this name.", name),
        field(
            "Tone",
            "How the model should sound in new chats. A chat keeps its tone.",
            column![
                dropdown(tones, Some(settings.tone.clone()), Message::SettingsTone).width(Fill),
                add,
                own
            ]
            .spacing(8),
        ),
        field(
            "Mode",
            "What new chats start with.",
            dropdown(
                Mode::ALL.to_vec(),
                Some(settings.mode),
                Message::SettingsMode
            )
            .width(Fill),
        ),
        field(
            "Chat width",
            "How wide the messages are. Full uses the whole window.",
            row(Width::ALL.map(|width| {
                button(text(width.to_string()).size(13).center())
                    .width(Fill)
                    .padding([8, 6])
                    .style(theme::choice(settings.width == width))
                    .on_press(Message::SettingsWidth(width))
                    .into()
            }))
            .spacing(6),
        ),
        field(
            "Memory of the model",
            "How much text it can keep in mind: your messages, its answers and documents. More \
             needs more RAM and is slower. Automatic picks what suits this computer.",
            dropdown(
                Context::ALL.to_vec(),
                Some(Context(settings.context)),
                Message::SettingsContext,
            )
            .width(Fill),
        ),
        field(
            "Creativity",
            "Precise is best for facts and code. Creative is good for stories and ideas, but it \
             makes more mistakes.",
            row(Creativity::ALL.map(|creativity| {
                button(text(creativity.to_string()).size(13).center())
                    .width(Fill)
                    .padding([8, 6])
                    .style(theme::choice(settings.creativity == creativity))
                    .on_press(Message::SettingsCreativity(creativity))
                    .into()
            }))
            .spacing(6),
        ),
        field(
            "Waiting time",
            "How long to wait for Ollama before giving up. Big models load slowly.",
            dropdown(
                [1, 2, 5, 10, 20].map(Minutes).to_vec(),
                Some(Minutes(settings.timeout_minutes)),
                Message::SettingsTimeout,
            )
            .width(Fill),
        ),
    ]
    .spacing(20)
    .padding(iced::padding::right(12));

    let buttons = row![
        space().width(Fill),
        action("Cancel").on_press(Message::CloseDialog),
        action("Save").on_press(Message::SaveSettings),
    ]
    .spacing(8);

    // The fields take the space that is left, so the buttons stay visible in a small window.
    container(
        column![
            header,
            smooth(
                scrollable(fields)
                    .style(theme::scrollbar)
                    .width(Fill)
                    .height(Fill)
            ),
            buttons
        ]
        .spacing(20)
        .height(Fill),
    )
    .width(480)
    .into()
}

fn field<'a>(
    label: &'a str,
    help: &'a str,
    input: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![
        row![text(label).size(14).font(theme::BOLD), info(help)]
            .spacing(4)
            .align_y(Center),
        input.into(),
    ]
    .spacing(4)
    .into()
}

/// A dropdown in the app's style.
pub fn dropdown<'a, T: Display + PartialEq + Clone + 'a>(
    options: Vec<T>,
    selected: Option<T>,
    on_select: impl Fn(T) -> Message + 'a,
) -> pick_list::PickList<'a, T, Vec<T>, T, Message> {
    pick_list(options, selected, on_select)
        .text_size(13)
        .padding([7, 12])
        .handle(theme::dropdown_arrow())
        .style(theme::dropdown)
        .menu_style(theme::dropdown_menu)
}
