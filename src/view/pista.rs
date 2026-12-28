//! The two figures on the screen: the pista in the corner and the worker next to the send button.

use super::icon_button;
use crate::{
    app::{App, Message, Page},
    buddy::{
        helper::{Event, Hint},
        mood::Mood,
        voice::Volume,
        worker::Ink,
    },
    chat::{Job, Phase},
    ollama::short_name,
    theme::{self, Icon},
    widget::{figure, pista},
};
use iced::{
    Center, Element, Fill,
    widget::{button, column, container, mouse_area, opaque, row, space, text},
};

/// How much room the pista in the corner needs next to the title of a chat.
pub const CORNER: f32 = 88.0;

/// Lets the helper explain `content` when the mouse stays on it.
pub fn hint<'a>(
    app: &App,
    content: impl Into<Element<'a, Message>>,
    hint: Hint,
) -> Element<'a, Message> {
    if !app.shown_settings().helper {
        return content.into();
    }
    mouse_area(content)
        .on_enter(Message::Helper(Event::Over(hint.clone())))
        .on_exit(Message::Helper(Event::Away(hint)))
        .into()
}

/// The helper and its bubble, in the top right corner above everything else.
pub fn corner(app: &App) -> Option<Element<'_, Message>> {
    if !app.shown_settings().helper {
        return None;
    }
    let said = app.helper.said.as_ref();
    let buddy = mouse_area(
        pista(app.helper_mood(), 74.0)
            .playful(true)
            .speech(said.map(|s| s.speech.clone())),
    )
    .on_press(Message::Helper(Event::Poke))
    .interaction(iced::mouse::Interaction::Pointer);
    let bubble = said.map(|said| {
        let muted = app.shown_settings().volume == Volume::Off;
        let small = |icon, event| {
            icon_button(icon)
                .width(24)
                .height(24)
                .on_press(Message::Helper(event))
        };
        let action = said.action.as_ref().map(|(label, message)| {
            button(text(*label).size(12))
                .padding([4, 10])
                .style(theme::choice(true))
                .on_press(message.clone())
        });
        let buttons = row![]
            .push(action)
            .push(space().width(Fill))
            .push(
                button(text("Hide Pista").size(11))
                    .padding([4, 8])
                    .style(theme::ghost_muted)
                    .on_press(Message::Helper(Event::GoAway)),
            )
            .push(small(
                if muted { Icon::Silent } else { Icon::Sound },
                Event::Mute,
            ))
            .push(small(Icon::Close, Event::Close))
            .spacing(2)
            .align_y(Center);
        let facts = said.facts.as_ref().map(|facts| {
            text(facts)
                .size(12)
                .line_height(1.4)
                .color(theme::muted())
                .wrapping(text::Wrapping::WordOrGlyph)
        });
        let words = column![text(said.line.text).size(13).line_height(1.45)]
            .push(facts)
            .push(opaque(buttons))
            .spacing(7);
        container(words)
            .width(300)
            .padding(iced::padding::all(9).left(14).top(11))
            .style(theme::bubble)
    });
    Some(
        container(
            row![]
                .push(bubble.map(|b| container(b).padding(iced::padding::top(12))))
                .push(buddy)
                .spacing(4),
        )
        .align_right(Fill)
        .padding(iced::padding::top(0).right(10))
        .into(),
    )
}

/// What the model is doing right now, in words.
fn doing(job: &Job) -> String {
    match (job.phase, job.mood) {
        (Phase::Loading, _) => format!("Loading {}", short_name(&job.model.name)),
        (Phase::Reading, Mood::Looking) => "Looking at your picture".to_owned(),
        (Phase::Reading, _) if job.read.is_some() => "Reading your documents".to_owned(),
        (Phase::Reading, _) => "Reading your message".to_owned(),
        (Phase::Thinking, mood) => match mood {
            Mood::Puzzled => "Thinking… is that right? Checking again",
            Mood::Counting => "Thinking about numbers",
            Mood::Coding => "Thinking about code",
            Mood::Planning => "Making a plan",
            Mood::Idea => "Got an idea",
            _ => "Thinking",
        }
        .to_owned(),
        (Phase::Writing, Mood::Coding) => "Writing code".to_owned(),
        (Phase::Writing, _) => "Writing the answer".to_owned(),
    }
}

/// The worker next to the send button, while the model works and a moment after that.
pub fn worker(app: &App) -> Option<Element<'_, Message>> {
    if !app.settings.worker {
        return None;
    }
    let page = match app.page {
        Page::Chat(id) => Some(id),
        _ => None,
    };
    let job = app.job.as_ref();
    let (mood, words) = match (job, app.cheer) {
        (Some(job), _) if job.chat.is_none() || job.chat == page => {
            let seconds = job.started.elapsed().as_secs();
            let words = doing(job);
            // While it writes, everybody can see how it goes on.
            let time = (job.phase != Phase::Writing && seconds > 0).then(|| format!("{seconds} s"));
            (job.mood, (words, time))
        }
        (None, Some((chat, mood))) if Some(chat) == page => {
            let words = match mood {
                Mood::Done => "Done!",
                Mood::Oops => "Oh no",
                _ => "Hm, that was empty",
            };
            (mood, (words.to_owned(), None))
        }
        _ => return None,
    };
    let (what, time) = words;
    let words = row![text(what).size(12).color(theme::muted())]
        .push(time.map(|t| text(t).size(12).color(theme::faint())))
        .spacing(6);
    // It stands on the message box, a little left of the send button.
    Some(
        row![
            space().width(Fill),
            container(words).padding(iced::padding::bottom(12)),
            figure(app.settings.figure, mood, ink(), 66.0),
        ]
        .spacing(2)
        .align_y(iced::Bottom)
        .padding(iced::padding::right(46))
        .into(),
    )
}

/// The colours of the think bubble in the current theme.
pub fn ink() -> Ink {
    let rgb = |color: iced::Color| {
        let [r, g, b, _] = color.into_rgba8();
        u32::from_be_bytes([0, r, g, b])
    };
    Ink {
        paper: rgb(theme::panel()),
        edge: rgb(theme::muted()),
        sign: rgb(theme::accent()),
    }
}
