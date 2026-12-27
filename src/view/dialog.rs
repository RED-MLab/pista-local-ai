//! Dialogs that cover the page: delete, settings and symbols.

use super::{
    icon_button, info, labelled,
    pista::{hint, ink},
    tip,
};
use crate::{
    app::{
        App, Context, Dialog, EditSettings, Item, Message, Minutes, PictureFor, SETTINGS_NAME, Tab,
    },
    buddy::{helper::Hint, mood::Mood, voice::Volume, worker::Worker},
    look::{self, Background, Look},
    ollama::{Model, bytes, short_name},
    prompt::{Mode, Tone, shorten},
    store::{Creativity, Id, Settings, Width},
    theme::{self, Icon},
    widget::{figure, pista, smooth},
};
use iced::{
    Center, Color, Element, Fill, Shrink,
    widget::{
        Column, button, center, column, container, image, mouse_area, opaque, pick_list, row,
        scrollable, space, text, text_editor, text_input,
    },
};
use std::fmt::Display;

pub fn view<'a>(app: &'a App, dialog: &'a Dialog) -> Element<'a, Message> {
    let content = match dialog {
        Dialog::Delete(item) => delete(app, *item),
        Dialog::DeleteModel(model) => delete_model(model),
        Dialog::Quit => quit(),
        Dialog::Settings(edit) => edit_settings(app, edit),
        Dialog::Symbol(id) => pick_symbol(app, *id),
    };
    let card = opaque(
        container(content)
            .padding(24)
            .max_height(660)
            .style(theme::floating),
    );
    // The settings make room for what the pista says about them.
    let explained = matches!(dialog, Dialog::Settings(_)) && app.shown_settings().helper;
    let right = if explained {
        (app.window.width - 640.0).clamp(24.0, 410.0)
    } else {
        24.0
    };
    opaque(
        mouse_area(
            center(card)
                .padding(iced::padding::all(24).right(right))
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
        text(body).size(14).color(theme::light()),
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
        text(body).size(14).color(theme::light()),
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

fn edit_settings<'a>(app: &'a App, edit: &'a EditSettings) -> Element<'a, Message> {
    let header = row![
        title("Settings"),
        space().width(Fill),
        icon_button(Icon::Close).on_press(Message::CloseDialog),
    ]
    .align_y(Center);
    let tabs = row(Tab::ALL.map(|tab| {
        let (icon, label) = match tab {
            Tab::You => (Icon::User, "You"),
            Tab::Look => (Icon::Palette, "Look"),
            Tab::Pista => (Icon::Chat, "Pista"),
            Tab::Answers => (Icon::Brain, "Answers"),
        };
        labelled(icon, label)
            .style(theme::sidebar_row(edit.tab == tab))
            .on_press(Message::SettingsTab(tab))
            .into()
    }))
    .spacing(6);

    let fields = match edit.tab {
        Tab::You => about_you(app, edit),
        Tab::Look => look(app, &edit.settings.look),
        Tab::Pista => buddies(app, edit),
        Tab::Answers => answers(app, edit),
    };
    let fields = fields.spacing(20).padding(iced::padding::right(14));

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
            tabs,
            smooth(
                scrollable(fields)
                    .style(theme::scrollbar)
                    .width(Fill)
                    .height(Fill)
            ),
            buttons
        ]
        .spacing(18)
        .height(Fill),
    )
    .width(560)
    .into()
}

fn about_you<'a>(app: &'a App, edit: &'a EditSettings) -> Column<'a, Message> {
    let settings = &edit.settings;
    let photo: Element<'_, Message> = match app.photo() {
        Some(photo) => image(photo.clone()).width(72).height(72).into(),
        None => container(Icon::User.size(28.0).color(theme::muted()))
            .center(72)
            .style(theme::outlined(theme::hover(), theme::line(), 36.0))
            .into(),
    };
    let look = &settings.look;
    let remove = look.photo.is_some().then(|| {
        labelled(Icon::Trash, "Remove")
            .style(theme::outline)
            .on_press(Message::SettingsLook(Look {
                photo: None,
                ..look.clone()
            }))
    });
    let name = text_input("Your name", &settings.name)
        .id(SETTINGS_NAME)
        .on_input(Message::SettingsName)
        .on_submit(Message::SaveSettings)
        .padding([10, 12])
        .style(theme::input);
    let about = text_editor(&app.about)
        .placeholder(
            "For example: I'm a student and I'm learning to code. Use simple English and short \
             answers.",
        )
        .on_action(Message::SettingsAbout)
        .size(14)
        .line_height(1.5)
        .padding([12, 14])
        .min_height(110)
        .max_height(210)
        .height(Shrink)
        .wrapping(text::Wrapping::WordOrGlyph)
        .style(theme::text_box);
    column![
        field(
            app,
            "set_photo",
            "Your photo",
            "It is shown next to your name and your messages. It stays on this computer.",
            row![
                photo,
                labelled(Icon::AddImage, "Pick a photo")
                    .style(theme::outline)
                    .on_press(Message::PickPicture(PictureFor::Photo)),
            ]
            .push(remove)
            .spacing(12)
            .align_y(Center),
        ),
        field(
            app,
            "set_name",
            "Your name",
            "The model calls you by this name.",
            name
        ),
        field(
            app,
            "set_about",
            "About you",
            "Every answer in every chat keeps this in mind, on top of the instructions of a \
             project. Short is best, because the model reads it each time.",
            about,
        ),
    ]
}

/// Buttons in lines of `columns`, all with the same width.
fn grid<'a>(
    columns: usize,
    items: impl Iterator<Item = Element<'a, Message>>,
) -> Column<'a, Message> {
    let mut items: Vec<_> = items.map(Some).collect();
    let mut lines = column![].spacing(8);
    for line in items.chunks_mut(columns) {
        let count = line.len();
        let mut buttons = row![].spacing(8);
        for item in line.iter_mut().filter_map(Option::take) {
            buttons = buttons.push(container(item).width(Fill));
        }
        // Empty places keep the last line in order.
        for _ in count..columns {
            buttons = buttons.push(space().width(Fill));
        }
        lines = lines.push(buttons);
    }
    lines
}

/// A small picture of a theme, which is a button too.
fn theme_card<'a>(one: look::Theme, look: &Look) -> Element<'a, Message> {
    let colors = one.colors();
    let bar = |width: f32, color| {
        container(space())
            .width(width)
            .height(5)
            .style(theme::filled(color, 2.5))
    };
    let window = row![
        container(column![bar(16.0, colors.light), bar(12.0, colors.faint)].spacing(5))
            .padding(7)
            .width(32)
            .height(Fill)
            .style(theme::filled(colors.sidebar, 0.0)),
        container(
            column![
                bar(34.0, colors.white),
                bar(24.0, colors.muted),
                container(space())
                    .width(Fill)
                    .height(13)
                    .style(theme::outlined(colors.panel, colors.accent, 6.0)),
            ]
            .spacing(5)
        )
        .padding(7)
        .width(Fill)
        .height(Fill)
        .style(theme::filled(colors.black, 0.0)),
    ]
    .height(52);
    let picked = look.theme == one;
    let card = button(
        column![
            container(window)
                .padding(1)
                .style(theme::outlined(colors.black, colors.line, 4.0)),
            text(one.to_string()).size(12).center().width(Fill),
        ]
        .spacing(6),
    )
    .width(Fill)
    .padding(6)
    .style(theme::choice(picked))
    // A theme brings the background that suits it, but never takes away an own picture.
    .on_press(Message::SettingsLook(Look {
        theme: one,
        accent: None,
        background: match look.background {
            Background::Own => Background::Own,
            _ => one.background(),
        },
        ..look.clone()
    }));
    tip(card, one.about().to_owned())
}

fn look<'a>(app: &'a App, look: &'a Look) -> Column<'a, Message> {
    let change = |change: &dyn Fn(&mut Look)| {
        let mut new = look.clone();
        change(&mut new);
        Message::SettingsLook(new)
    };
    let small = |label: String, picked: bool, message: Message| {
        button(text(label).size(13).center().width(Fill))
            .width(Fill)
            .padding([8, 6])
            .style(theme::choice(picked))
            .on_press(message)
            .into()
    };

    let themes = grid(5, look::Theme::ALL.iter().map(|t| theme_card(*t, look)));

    let dot = |color: iced::Color, picked: bool, message: Message| -> Element<'_, Message> {
        button(
            container(space())
                .width(20)
                .height(20)
                .style(theme::filled(color, 10.0)),
        )
        .padding(5)
        .style(move |_: &iced::Theme, _| button::Style {
            border: iced::Border {
                color: if picked {
                    theme::white()
                } else {
                    iced::Color::TRANSPARENT
                },
                width: 1.5,
                radius: 15.0.into(),
            },
            ..button::Style::default()
        })
        .on_press(message)
        .into()
    };
    let accents = row(look::ACCENTS.map(|hex| {
        let [_, r, g, b] = hex.to_be_bytes();
        dot(
            iced::Color::from_rgb8(r, g, b),
            look.accent == Some(hex),
            change(&|l| l.accent = Some(hex)),
        )
    }))
    .push(
        button(text("From the theme").size(12))
            .padding([6, 10])
            .style(theme::choice(look.accent.is_none()))
            .on_press(change(&|l| l.accent = None)),
    )
    .spacing(3)
    .align_y(Center);

    let backgrounds = Background::ALL.iter().map(|background| {
        let message = if *background == Background::Own && look.picture.is_none() {
            Message::PickPicture(PictureFor::Background)
        } else {
            change(&|l| l.background = *background)
        };
        small(
            background.to_string(),
            look.background == *background,
            message,
        )
    });
    let mut backgrounds = grid(4, backgrounds);
    if look.background == Background::Own {
        let covers = row(Look::COVERS.map(|cover| {
            small(
                format!("{cover}%"),
                look.cover == cover,
                change(&|l| l.cover = cover),
            )
        }))
        .spacing(6);
        backgrounds = backgrounds.push(
            row![
                labelled(Icon::AddImage, "Pick another")
                    .style(theme::outline)
                    .on_press(Message::PickPicture(PictureFor::Background)),
                text("Covered by").size(13).color(theme::muted()),
                covers,
            ]
            .spacing(10)
            .align_y(Center),
        );
    }

    let sizes = row(Look::SIZES.map(|size| {
        small(
            format!("{size}%"),
            look.size == size,
            change(&|l| l.size = size),
        )
    }))
    .spacing(6);

    column![
        field(
            app,
            "set_theme",
            "Theme",
            "Click one to see it at once. It is kept when you click Save.",
            themes
        ),
        field(
            app,
            "set_accent",
            "Colour of the outlines",
            "For the thin lines around what matters, like the message box.",
            accents
        ),
        field(
            app,
            "set_background",
            "Background",
            "Behind your messages. An own picture stays on this computer. The more it is covered, \
             the easier the text is to read.",
            backgrounds
        ),
        field(
            app,
            "set_size",
            "Size of everything",
            "It changes when you click Save.",
            sizes
        ),
    ]
}

fn buddies<'a>(app: &'a App, edit: &'a EditSettings) -> Column<'a, Message> {
    let settings = &edit.settings;
    let switch = |on: bool, message: fn(bool) -> Message| {
        row([(true, "On"), (false, "Off")].map(|(value, label)| {
            button(text(label).size(13).center())
                .width(90)
                .padding([8, 6])
                .style(theme::choice(on == value))
                .on_press(message(value))
                .into()
        }))
        .spacing(6)
    };
    let volumes = row(Volume::ALL.map(|volume| {
        button(text(volume.to_string()).size(13).center())
            .width(Fill)
            .padding([8, 6])
            .style(theme::choice(settings.volume == volume))
            .on_press(Message::SettingsVolume(volume))
            .into()
    }))
    .spacing(6);
    let line = |buddy: Mood, control| {
        row![pista(buddy, 84.0), control]
            .spacing(16)
            .align_y(Center)
    };
    let mut all = column![
        field(
            app,
            "set_buddies",
            "Pista in the corner",
            "Explains what you point at, and gives a tip now and then. Click it for more. It is \
             quiet while an answer is written.",
            line(Mood::Wave, switch(settings.helper, Message::SettingsHelper)),
        ),
        field(
            app,
            "set_buddies",
            "Worker next to the send button",
            "Shows in its think bubble what the model is doing: loading, reading, thinking, \
             calculating, writing code and more.",
            workers(settings),
        ),
    ];
    if settings.helper {
        all = all.push(field(
            app,
            "set_voice",
            "Voice",
            "How loud the pista in the corner talks. The bubble with the text is always there.",
            volumes,
        ));
    }
    all
}

/// All workers to choose from. They show what they do, and the last button sends them home.
fn workers<'a>(settings: &Settings) -> Column<'a, Message> {
    let moods = [
        Mood::Thinking,
        Mood::Counting,
        Mood::Coding,
        Mood::Idea,
        Mood::Planning,
        Mood::Writing,
    ];
    let cards = Worker::ALL.into_iter().zip(moods).map(|(worker, mood)| {
        button(
            column![
                figure(worker, mood, ink(), 72.0),
                text(worker.to_string()).size(12).center().width(Fill),
            ]
            .align_x(Center),
        )
        .width(Fill)
        .padding([6, 4])
        .style(theme::choice(settings.worker && settings.figure == worker))
        .on_press(Message::SettingsWorker(Some(worker)))
        .into()
    });
    grid(3, cards).push(
        button(text("No worker").size(13).center())
            .padding([8, 14])
            .style(theme::choice(!settings.worker))
            .on_press(Message::SettingsWorker(None)),
    )
}

fn answers<'a>(app: &'a App, edit: &'a EditSettings) -> Column<'a, Message> {
    let EditSettings {
        settings, new_tone, ..
    } = edit;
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
                    container(text(&tone.0).size(13).color(theme::light())).width(Fill),
                    icon_button(Icon::Trash).on_press(Message::SettingsRemoveTone(tone.clone())),
                ]
                .spacing(8)
                .align_y(Center),
            )
            .padding(iced::padding::all(4).left(12))
            .style(theme::filled(theme::hover(), 8.0)),
        );
    }

    column![
        field(
            app,
            "tone",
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
            app,
            "mode",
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
            app,
            "set_width",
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
            app,
            "set_context",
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
            app,
            "set_creativity",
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
            app,
            "set_waiting",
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
}

/// Many small symbols for a project, or an own picture.
fn pick_symbol(app: &App, id: Id) -> Element<'_, Message> {
    let project = app.project(id);
    let current = project
        .filter(|p| p.picture.is_none())
        .map(|p| look::symbol(p.symbol.as_deref()));
    let symbols = look::SYMBOLS.iter().map(|(name, letter)| {
        button(container(text(*letter).font(theme::ICONS).size(19).line_height(1.0)).center_x(Fill))
            .width(Fill)
            .padding([11, 0])
            .style(theme::choice(current == Some(*letter)))
            .on_press(Message::PickSymbol(id, name))
            .into()
    });
    let name = project.map_or("", |p| p.name.as_str());
    column![
        row![
            title(format!("Symbol for “{}”", shorten(name, 26))),
            space().width(Fill),
            icon_button(Icon::Close).on_press(Message::CloseDialog),
        ]
        .align_y(Center),
        grid(10, symbols),
        row![
            text("Or use your own picture, like a logo.")
                .size(13)
                .color(theme::muted()),
            space().width(Fill),
            labelled(Icon::AddImage, "Pick a picture")
                .style(theme::outline)
                .on_press(Message::PickPicture(PictureFor::Project(id))),
        ]
        .align_y(Center),
    ]
    .spacing(18)
    .width(560)
    .into()
}

fn field<'a>(
    app: &App,
    about: &'static str,
    label: &'a str,
    help: &'a str,
    input: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let content = column![
        row![text(label).size(14).font(theme::BOLD), info(help)]
            .spacing(4)
            .align_y(Center),
        input.into(),
    ]
    .spacing(6);
    hint(app, content, Hint::new(about))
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
