//! The main area: messages, the input and the pickers below it.

use super::{
    dialog::dropdown,
    icon_button, info, labelled,
    pista::{self, hint},
    project_symbol, tip, tip_above,
};
use crate::{
    app::{App, Message, Page, ToneChoice},
    buddy::helper::Hint,
    catalog::{self, Shelf},
    chat::{INPUT, Job, MESSAGES, Models, Notice, Phase, Retry},
    files::{Attachment, Kind},
    ollama::{Failure, Model, Problem, bytes, short_name},
    prompt::{Mode, Tone, shorten},
    setup::{self, Setup},
    store::{self, Id, Role},
    system::{self, SHORTCUT_KEY},
    theme::{self, Icon},
    widget::smooth,
};
use iced::{
    Center, Element, Fill, FillPortion, Right, Shrink, Theme,
    keyboard::{Key, key::Named},
    widget::{
        button, center, column, container, image, markdown, progress_bar, rich_text, right, row,
        rule, scrollable, space, stack, text, text_editor, tooltip,
    },
};

pub fn view(app: &App) -> Element<'_, Message> {
    let body = match app.page {
        Page::New => welcome(app),
        Page::Chat(id) => messages(app, id),
        Page::Project(id) => project(app, id),
        Page::Models => super::models::view(app),
        Page::Guide => super::guide::view(app),
    };
    // There is always something in the notice's place, so that the input stays the same widget
    // and keeps its focus.
    let notice = match (&app.setup, &app.notice) {
        (Some(setup), _) => centered(app, setup_card(setup)),
        // The first steps on the empty page say the same.
        (None, Some(notice))
            if app.page == Page::New && notice.failure == Failure::not_installed() =>
        {
            space().into()
        }
        (None, Some(notice)) => centered(app, notice_card(notice, app.copied.as_deref())),
        (None, None) => space().into(),
    };
    let composer = match app.page {
        Page::Models | Page::Guide => space().into(),
        _ => centered(app, composer(app)),
    };
    let worker: Element<'_, Message> = match pista::worker(app) {
        Some(worker) if !matches!(app.page, Page::Models | Page::Guide) => centered(app, worker),
        _ => space().into(),
    };
    column![header(app), body, worker, notice, composer]
        .width(Fill)
        .height(Fill)
        .into()
}

/// Puts the content in the middle, as wide as the user likes it.
fn centered<'a>(app: &App, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(container(content).max_width(app.settings.width.pixels()))
        .center_x(Fill)
        .padding([0, 28])
        .into()
}

fn mode_and_tone(app: &App) -> (Mode, &Tone) {
    match app.page {
        Page::Chat(id) => app
            .chat(id)
            .map_or((app.draft.mode, &app.draft.tone), |c| (c.mode, &c.tone)),
        _ => (app.draft.mode, &app.draft.tone),
    }
}

pub fn mode_icon(mode: Mode) -> Icon {
    match mode {
        Mode::Normal => Icon::Chat,
        Mode::Code => Icon::Code,
        Mode::Education => Icon::Education,
    }
}

fn chip<'a>(icon: Element<'a, Message>, label: String) -> container::Container<'a, Message> {
    container(row![icon, text(label).size(12)].spacing(6).align_y(Center))
        .padding([4, 10])
        .style(|theme: &Theme| container::Style {
            text_color: Some(theme::light()),
            ..theme::outlined(theme::panel(), theme::line(), 12.0)(theme)
        })
}

/// The chat's name, its mode and its tone.
fn header(app: &App) -> Element<'_, Message> {
    let mut line = row![].spacing(8).align_y(Center);
    if app.settings.sidebar_hidden {
        line = line
            .push(super::sidebar::toggle(app))
            .push(icon_button(Icon::Plus).on_press(Message::NewChat));
    }
    let chat = match app.page {
        Page::Chat(id) => app.chat(id),
        _ => None,
    };
    if let Some(chat) = chat {
        let title = text(shorten(&chat.title, 60))
            .size(14)
            .font(theme::BOLD)
            .wrapping(text::Wrapping::None);
        line = line.push(container(title).width(Fill).clip(true));
        if let Some(project) = chat.project.and_then(|g| app.project(g)) {
            line = line.push(chip(
                project_symbol(app, project, 12.0),
                shorten(&project.name, 18),
            ));
        }
        line = line
            .push(chip(
                mode_icon(chat.mode).size(12.0).into(),
                chat.mode.to_string(),
            ))
            .push(chip(Icon::Lock.size(12.0).into(), chat.tone.to_string()));
    }
    // The pista in the corner needs some room.
    let right = if app.shown_settings().helper {
        pista::CORNER
    } else {
        20.0
    };
    let line = container(line)
        .padding(iced::padding::left(20).right(right))
        .center_y(51)
        .width(Fill);
    // The empty pages look calmer without a line.
    let below: Element<'_, Message> = match chat {
        Some(_) => rule::horizontal(1).style(theme::divider).into(),
        None => space().height(1).into(),
    };
    column![line, below].into()
}

fn welcome(app: &App) -> Element<'_, Message> {
    let name = app.settings.name.trim();
    let hello = match greeting(system::local_hour()) {
        hello if name.is_empty() => hello.to_owned(),
        hello => format!("{hello}, {}", shorten(name, 30)),
    };
    let (mode, _) = mode_and_tone(app);
    let about = match mode {
        Mode::Normal => "A general assistant for questions, writing and ideas.",
        Mode::Code => "Working code with short explanations.",
        Mode::Education => "A patient tutor that explains things step by step.",
    };
    let mark = container(mode_icon(mode).size(22.0))
        .center(52)
        .style(theme::outlined(theme::sidebar(), theme::accent(), 16.0));
    let mut lines = column![
        mark,
        space().height(6),
        text(hello).size(32).font(theme::BOLD).center(),
        text("What can I help you with?")
            .size(16)
            .color(theme::light())
            .center(),
        text(about).size(14).color(theme::muted()).center(),
    ]
    .spacing(12)
    .align_x(Center);
    if let Some(project) = app.draft.project.and_then(|g| app.project(g)) {
        lines = lines.push(
            container(
                row![
                    project_symbol(app, project, 13.0),
                    text(format!("In {}", shorten(&project.name, 30))).size(13),
                    icon_button(Icon::Close)
                        .width(22)
                        .height(22)
                        .on_press(Message::LeaveProject),
                ]
                .spacing(8)
                .align_y(Center),
            )
            .padding(iced::padding::all(4).left(12))
            .style(theme::outlined(theme::panel(), theme::line(), 14.0)),
        );
    }
    if let Some(steps) = first_steps(app) {
        lines = lines.push(space().height(2)).push(steps);
    } else if app.input.text().trim().is_empty() {
        let ideas = row(ideas(mode).map(|(label, text_)| {
            hint(
                app,
                button(text(label).size(13))
                    .padding([8, 14])
                    .style(theme::link)
                    .on_press(Message::UseIdea(text_)),
                Hint::new("idea"),
            )
        }))
        .spacing(8);
        lines = lines.push(space().height(4)).push(ideas);
    }
    center(lines).padding([12, 24]).into()
}

fn greeting(hour: u32) -> &'static str {
    match hour {
        5..12 => "Good morning",
        12..18 => "Good afternoon",
        _ => "Good evening",
    }
}

/// Things to try, for people who don't know how to start.
fn ideas(mode: Mode) -> [(&'static str, &'static str); 4] {
    match mode {
        Mode::Normal => [
            ("Write an email", "Write a short, polite email to "),
            ("Explain simply", "Explain in simple words: "),
            ("Make a plan", "Make a simple plan for "),
            (
                "Improve my text",
                "Improve this text and list what you changed:\n\n",
            ),
        ],
        Mode::Code => [
            ("Write a program", "Write a small Python program that "),
            ("Explain code", "Explain this code step by step:\n\n"),
            (
                "Find the bug",
                "Find the mistake in this code and fix it:\n\n",
            ),
            ("Write tests", "Write tests for this code:\n\n"),
        ],
        Mode::Education => [
            ("Teach me a topic", "Teach me the basics of "),
            ("Quiz me", "Ask me five questions, one at a time, about "),
            ("Solve step by step", "Help me solve this step by step: "),
            ("Study plan", "Make a study plan for one week about "),
        ],
    }
}

/// What a new user has to do before the first chat. `None` when everything is ready.
fn first_steps(app: &App) -> Option<Element<'_, Message>> {
    let missing = app.setup.is_some()
        || app
            .notice
            .as_ref()
            .is_some_and(|n| n.failure.problem == Problem::NotInstalled);
    let no_model = matches!(&app.models, Models::Ready(models) if models.is_empty());
    if !missing && !no_model {
        return None;
    }
    let step = |done: bool, number: &'static str, title: &'static str, help: &'static str| {
        let mark: Element<'_, Message> = if done {
            Icon::Check.size(13.0).into()
        } else {
            text(number).size(13).font(theme::BOLD).into()
        };
        row![
            container(mark)
                .center(26)
                .style(theme::outlined(theme::black(), theme::line(), 13.0)),
            column![
                text(title).size(14).font(theme::BOLD).color(if done {
                    theme::muted()
                } else {
                    theme::white()
                }),
                text(help).size(12).color(theme::muted()),
            ]
            .spacing(2)
            .width(Fill),
        ]
        .spacing(12)
        .align_y(Center)
    };
    let small = |label: String, message: Option<Message>| {
        button(text(label).size(13))
            .padding([7, 12])
            .style(theme::choice(true))
            .on_press_maybe(message)
    };
    let install = step(
        !missing,
        "1",
        "Install Ollama",
        "The free program that runs the models.",
    )
    .push(missing.then(|| match app.setup {
        Some(_) => small("Installing…".to_owned(), None),
        None => small("Install".to_owned(), Some(Message::InstallOllama)),
    }));
    let pick = app.room().and_then(|room| {
        let picks = catalog::picks(Shelf::Chat, room, app.client.context);
        picks.into_iter().next()
    });
    let mut model = step(
        false,
        "2",
        "Get a model",
        "The brain that answers you. This one suits your computer.",
    );
    if let Some(pick) = pick {
        let (label, message) = match app.downloads.first() {
            Some(download) => (download.percent(), None),
            None => (
                format!(
                    "{} {}  ·  {}",
                    pick.family.name,
                    pick.size.size,
                    bytes(pick.choice.bytes())
                ),
                no_model.then(|| Message::Install(pick.choice.tag.clone())),
            ),
        };
        model = model.push(small(label, message));
    }
    let model = model.push(
        button(text("See all").size(13))
            .padding([7, 12])
            .style(theme::outline)
            .on_press(Message::ShowModels(Shelf::Chat)),
    );
    let ask = step(
        false,
        "3",
        "Ask something",
        "Write a message below. The first answer takes a little longer.",
    )
    .push(
        button(text("Read the guide").size(13))
            .padding([7, 12])
            .style(theme::outline)
            .on_press(Message::Open(Page::Guide)),
    );
    let steps = column![install, model, ask].spacing(14);
    Some(
        container(steps)
            .max_width(620)
            .padding(18)
            .style(theme::outlined(theme::sidebar(), theme::line(), 16.0))
            .into(),
    )
}

/// A project's own page, with its instructions, documents and chats.
fn project(app: &App, id: Id) -> Element<'_, Message> {
    let Some(project) = app.project(id) else {
        return space().into();
    };
    let title = |label, help| {
        row![text(label).size(15).font(theme::BOLD), info(help)]
            .spacing(6)
            .align_y(Center)
    };
    let instructions = text_editor(&app.instructions)
        .placeholder("For example: I study biology. Use simple English and short answers.")
        .on_action(Message::Instructions)
        .size(14)
        .line_height(1.5)
        .padding([12, 14])
        .min_height(70)
        .max_height(170)
        .height(Shrink)
        .wrapping(text::Wrapping::WordOrGlyph)
        .style(theme::text_box);

    let mut files = column![].spacing(6);
    for file in &project.files {
        files = files.push(
            container(
                row![
                    Icon::File.size(14.0).color(theme::muted()),
                    container(text(shorten(&file.name, 60)).size(14)).width(Fill),
                    text(pages(file.tokens)).size(12).color(theme::muted()),
                    icon_button(Icon::Trash)
                        .on_press_with(|| Message::RemoveProjectFile(file.clone())),
                ]
                .spacing(10)
                .align_y(Center),
            )
            .padding(iced::padding::all(5).left(14))
            .style(theme::outlined(theme::sidebar(), theme::line(), 10.0)),
        );
    }
    let tokens: usize = project.files.iter().map(|f| f.tokens).sum();
    if tokens > app.client.context as usize * 45 / 100 {
        files = files.push(
            text(
                "These are more than the model can keep in mind at once. For each question, the \
                 app picks the parts that fit best.",
            )
            .size(12)
            .color(theme::muted()),
        );
    }
    let add = labelled(
        Icon::Attach,
        if app.reading > 0 {
            "Reading…"
        } else {
            "Add documents"
        },
    )
    .style(theme::outline)
    .on_press_maybe((app.reading == 0).then_some(Message::PickFiles(Some(id))));

    let chats: Vec<_> = app.chats_in(Some(id)).collect();
    let mut list = column![
        row![
            hint(
                app,
                tip(
                    button(project_symbol(app, project, 24.0))
                        .padding(8)
                        .style(theme::outline)
                        .on_press(Message::AskSymbol(id)),
                    "Change the symbol".to_owned()
                ),
                Hint::new("symbol")
            ),
            text(&project.name).size(24).font(theme::BOLD),
            space().width(Fill),
            labelled(Icon::Plus, "New chat")
                .style(theme::outline)
                .on_press(Message::NewChat),
        ]
        .spacing(12)
        .align_y(Center),
        column![
            title(
                "Instructions",
                "Every chat in this project follows them. They are saved while you type."
            ),
            hint(app, instructions, Hint::new("instructions"))
        ]
        .spacing(8),
        column![
            title(
                "Documents",
                "Every chat in this project can read them. PDF, Word, PowerPoint, text and code \
                 files work. They stay on this computer."
            ),
            files,
            hint(app, add, Hint::new("documents"))
        ]
        .spacing(8),
    ]
    .spacing(24);
    let mut rows = column![title(
        "Chats",
        "Write a message below to start a new chat in this project. To move an old chat here, \
         click the three dots next to it in the list."
    )]
    .spacing(8);
    if chats.is_empty() {
        rows = rows.push(
            text("No chats yet. Write a message below to start one here.")
                .size(13)
                .color(theme::muted()),
        );
    }
    for chat in chats {
        rows = rows.push(
            button(
                row![
                    mode_icon(chat.mode).size(14.0).color(theme::muted()),
                    container(
                        text(shorten(&chat.title, 80))
                            .size(14)
                            .wrapping(text::Wrapping::None)
                    )
                    .width(Fill)
                    .clip(true),
                    text(chat.mode.to_string()).size(12).color(theme::muted()),
                ]
                .spacing(12)
                .align_y(Center),
            )
            .width(Fill)
            .padding([12, 16])
            .style(theme::outline)
            .on_press(Message::Open(Page::Chat(chat.id))),
        );
    }
    list = list.push(rows);
    quiet_scroll(centered(app, container(list).padding([20, 0])))
}

/// How long a document is, in words that everybody knows.
fn pages(tokens: usize) -> String {
    match tokens / 700 {
        0 => "less than a page".to_owned(),
        1 => "about 1 page".to_owned(),
        n => format!("about {n} pages"),
    }
}

pub fn scroll<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    smooth(page(content).on_scroll(Message::Scrolled))
}

/// The same for pages that don't care how far they are scrolled. They don't have to be made again
/// for every step, so scrolling needs less work.
pub fn quiet_scroll<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    smooth(page(content))
}

fn page<'a>(content: Element<'a, Message>) -> scrollable::Scrollable<'a, Message> {
    scrollable(content)
        .id(MESSAGES)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(8)
                .scroller_width(8)
                .margin(2),
        ))
        .style(theme::scrollbar)
        .width(Fill)
        .height(Fill)
}

fn messages(app: &App, id: Id) -> Element<'_, Message> {
    let mut list = column![].spacing(32);
    let job = app.job.as_ref().filter(|j| j.chat == Some(id));
    if let Some((_, conversation)) = app.conversation() {
        let hidden = conversation.messages.len().saturating_sub(app.shown);
        if hidden > 0 {
            list = list.push(
                container(
                    labelled(Icon::ArrowUp, format!("Show earlier messages ({hidden})"))
                        .style(theme::outline)
                        .on_press(Message::ShowEarlier),
                )
                .center_x(Fill),
            );
        }
        let all = conversation.messages.iter().zip(&conversation.rendered);
        let last = conversation.messages.len();
        for (i, (message, rendered)) in all.enumerate().skip(hidden) {
            list = list.push(match (message.role, rendered) {
                (Role::Assistant, Some(content)) => {
                    let writing = job.is_some() && i + 1 == last;
                    reply(app, message, content, i, writing, i + 1 == last)
                }
                _ => question(app, message, i, job.is_none() && app.job.is_none()),
            });
        }
    }
    // The pista above the input shows the same.
    if let Some(job) = job.filter(|j| j.phase != Phase::Writing && !app.settings.worker) {
        list = list.push(progress(job));
    }
    let list = scroll(centered(
        app,
        container(list).padding(iced::padding::top(24).bottom(36)),
    ));
    if app.at_end {
        // Always a stack, so that the scroll position survives.
        return stack![list, space()].into();
    }
    let down = icon_button(Icon::ArrowDown)
        .width(34)
        .height(34)
        .style(|t, s| {
            let mut style = theme::outline(t, s);
            style.border.radius = 17.0.into();
            style
        })
        .on_press(Message::GoToEnd);
    stack![
        list,
        container(down)
            .align_bottom(Fill)
            .center_x(Fill)
            .padding(iced::padding::bottom(10))
    ]
    .into()
}

fn question<'a>(
    app: &'a App,
    message: &'a store::Message,
    index: usize,
    may_edit: bool,
) -> Element<'a, Message> {
    let bubble = container(
        text(&message.content)
            .size(16)
            .line_height(1.5)
            .wrapping(text::Wrapping::WordOrGlyph),
    )
    .padding([12, 18])
    .style(theme::filled(theme::hover(), 20.0));
    let mut content = column![].spacing(6).align_x(Right);
    for file in &message.attachments {
        content = content.push(attachment(app, file));
    }
    let buttons = row![
        hint(
            app,
            copy_button(&message.content, app.copied.as_deref()),
            Hint::new("copy")
        ),
        hint(
            app,
            icon_button(Icon::Pencil).on_press_maybe(may_edit.then_some(Message::Edit(index))),
            Hint::new("edit")
        ),
    ];
    let content = content.push(bubble).push(buttons);
    let photo = app.photo().map(|p| image(p.clone()).width(32).height(32));
    // At most four fifths of the line, on the right.
    row![
        space().width(FillPortion(1)),
        right(content).width(FillPortion(4))
    ]
    .push(photo.map(|p| container(p).padding(iced::padding::left(10).top(7))))
    .into()
}

/// A picture, or the name of a document.
fn attachment<'a>(app: &'a App, file: &'a Attachment) -> Element<'a, Message> {
    match app.thumbnails.get(&file.file) {
        Some(picture) => image(picture.clone()).width(240).into(),
        None => file_chip(file.kind, &file.name, None),
    }
}

fn file_chip<'a>(kind: Kind, name: &str, remove: Option<Message>) -> Element<'a, Message> {
    let icon = match kind {
        Kind::Document => Icon::File,
        Kind::Picture => Icon::Image,
    };
    let close = remove.map(|message| {
        icon_button(Icon::Close)
            .width(22)
            .height(22)
            .on_press(message)
    });
    container(
        row![
            icon.size(13.0).color(theme::muted()),
            text(shorten(name, 34)).size(13)
        ]
        .push(close)
        .spacing(8)
        .align_y(Center)
        .height(24),
    )
    .padding([4, 12])
    .style(theme::outlined(theme::panel(), theme::line(), 10.0))
    .into()
}

fn reply<'a>(
    app: &'a App,
    message: &'a store::Message,
    content: &'a markdown::Content,
    index: usize,
    writing: bool,
    last: bool,
) -> Element<'a, Message> {
    let viewer = Viewer {
        copied: app.copied.as_deref(),
    };
    let body = markdown::view_with(content.items(), markdown_settings(16), &viewer);
    if writing {
        return column![]
            .push(thoughts_so_far(message))
            .push(body)
            .spacing(10)
            .width(Fill)
            .into();
    }
    let thoughts = message.thinking.as_ref().map(|thoughts| {
        let open = app.thoughts == Some(index);
        let arrow = if open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        };
        let head = button(
            row![
                Icon::Brain.size(13.0),
                text("Thoughts").size(13),
                arrow.size(12.0)
            ]
            .spacing(7)
            .align_y(Center),
        )
        .padding([5, 10])
        .style(theme::ghost_muted)
        .on_press(Message::ToggleThoughts(index));
        column![hint(app, head, Hint::new("thoughts"))].push(open.then(|| {
            container(
                text(thoughts.trim())
                    .size(14)
                    .line_height(1.5)
                    .color(theme::muted())
                    .wrapping(text::Wrapping::WordOrGlyph),
            )
            .width(Fill)
            .padding([12, 16])
            .style(theme::outlined(theme::sidebar(), theme::line(), 12.0))
        }))
    });
    let mut facts = Vec::new();
    if let Some(speed) = message.tokens_per_second {
        facts.push(format!("{speed:.1} tokens/s"));
    }
    facts.extend(message.model.as_deref().map(short_name));
    facts.extend(message.note.clone());
    facts.extend(message.read.clone());
    let again = last.then(|| {
        let button = tip_above(
            icon_button(Icon::Again).on_press_maybe(app.job.is_none().then_some(Message::Again)),
            "Answer again",
        );
        hint(app, button, Hint::new("again"))
    });
    let read = message.read.is_some().then(|| {
        info(
            "Your files are longer than what the model can keep in mind, so it got the parts that \
             fit your question best. You can raise “Memory of the model” in the settings, or ask \
             about one part at a time.",
        )
    });
    let facts = text(facts.join("  ·  ")).size(12).color(theme::muted());
    let copy = copy_button(&message.content, viewer.copied);
    let footer = row![hint(app, copy, Hint::new("copy"))]
        .push(again)
        .push(hint(app, facts, Hint::new("speed")))
        .push(read)
        .spacing(6)
        .align_y(Center);
    column![]
        .push(thoughts)
        .push(body)
        .push(footer)
        .spacing(10)
        .width(Fill)
        .into()
}

/// The newest part of what the model thinks, so that the waiting is less boring.
fn thoughts_so_far(message: &store::Message) -> Option<Element<'_, Message>> {
    let thoughts = message.thinking.as_ref()?;
    if !message.content.is_empty() {
        return None;
    }
    let start = thoughts.char_indices().rev().nth(260).map_or(0, |(i, _)| i);
    Some(
        text(shorten(&thoughts[start..], 280))
            .size(13)
            .line_height(1.5)
            .color(theme::muted())
            .wrapping(text::Wrapping::WordOrGlyph)
            .into(),
    )
}

fn copy_button<'a>(content: &'a str, copied: Option<&str>) -> Element<'a, Message> {
    let icon = if copied == Some(content) {
        Icon::Check
    } else {
        Icon::Copy
    };
    icon_button(icon)
        .on_press_with(move || Message::Copy(content.to_owned()))
        .into()
}

/// What the model is doing before the first words arrive.
fn progress(job: &Job) -> Element<'_, Message> {
    let what = match job.phase {
        Phase::Loading => format!("Loading model {}", short_name(&job.model.name)),
        Phase::Reading => "Reading your message".to_owned(),
        Phase::Thinking => "Thinking".to_owned(),
        Phase::Writing => String::new(),
    };
    let seconds = job.started.elapsed().as_secs();
    let label = if seconds > 0 {
        format!("{what}…  {seconds} s")
    } else {
        format!("{what}…")
    };
    text(label).size(14).color(theme::muted()).into()
}

/// Text with formatting, for the guide.
pub fn markdown_view(content: &markdown::Content, size: u32) -> Element<'_, Message> {
    markdown::view_with(
        content.items(),
        markdown_settings(size),
        &Viewer { copied: None },
    )
}

fn markdown_settings(size: u32) -> markdown::Settings {
    let style = markdown::Style {
        font: theme::UI,
        inline_code_highlight: markdown::Highlight {
            background: theme::hover().into(),
            border: iced::border::rounded(5),
        },
        inline_code_padding: iced::padding::horizontal(2).vertical(1),
        inline_code_color: theme::white(),
        inline_code_font: theme::MONO,
        code_block_font: theme::MONO,
        link_color: theme::white(),
    };
    markdown::Settings {
        h1_size: 26.0.into(),
        h2_size: 22.0.into(),
        h3_size: 19.0.into(),
        h4_size: 17.0.into(),
        h5_size: 16.0.into(),
        h6_size: 16.0.into(),
        code_size: 14.0.into(),
        spacing: 16.0.into(),
        ..markdown::Settings::with_text_size(size, style)
    }
}

/// Draws replies, with a header and a copy button on code blocks.
struct Viewer<'a> {
    copied: Option<&'a str>,
}

impl<'a> markdown::Viewer<'a, Message> for Viewer<'a> {
    fn on_link_click(url: markdown::Uri) -> Message {
        Message::OpenLink(url)
    }

    fn paragraph(
        &self,
        settings: markdown::Settings,
        content: &markdown::Text,
    ) -> Element<'a, Message> {
        let mut spans: Vec<_> = content
            .spans(settings.style)
            .iter()
            .cloned()
            .map(|span| {
                let is_link = span.link.is_some();
                span.underline(is_link)
            })
            .collect();
        separate_styles(&mut spans);
        rich_text(spans)
            .on_link_click(Self::on_link_click)
            .size(settings.text_size)
            .line_height(1.6)
            .wrapping(text::Wrapping::WordOrGlyph)
            .into()
    }

    fn code_block(
        &self,
        _settings: markdown::Settings,
        language: Option<&'a str>,
        code: &'a str,
        _lines: &'a [markdown::Text],
    ) -> Element<'a, Message> {
        let language = language.filter(|l| !l.is_empty()).unwrap_or("code");
        let header = row![
            text(language).size(12).color(theme::muted()),
            space().width(Fill),
            copy_button(code, self.copied),
        ]
        .align_y(Center);
        let body = scrollable(
            container(
                text(code.trim_end())
                    .font(theme::MONO)
                    .size(13)
                    .line_height(1.5)
                    .wrapping(text::Wrapping::None),
            )
            .padding(iced::padding::horizontal(14).bottom(18).top(2)),
        )
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new()
                .width(6)
                .scroller_width(6)
                .margin(2),
        ))
        .style(theme::scrollbar)
        .width(Fill);
        container(column![
            container(header).padding(iced::padding::left(14).right(6).vertical(4)),
            body
        ])
        .width(Fill)
        .style(theme::outlined(theme::sidebar(), theme::line(), 12.0))
        .into()
    }
}

/// Iced draws a whole word in the font of its first letter, so in "(`code`" the code would get
/// the font of the bracket. An invisible space in between makes them two words.
fn separate_styles(spans: &mut [text::Span<'static, markdown::Uri>]) {
    for i in 1..spans.len() {
        let (before, after) = spans.split_at_mut(i);
        let (left, right) = (&mut before[i - 1], &after[0]);
        let styled = right.font.is_some_and(|f| f != theme::UI) && left.font != right.font;
        let touching = left.text.ends_with(|c: char| !c.is_whitespace())
            && right.text.starts_with(|c: char| !c.is_whitespace());
        if styled && touching {
            left.text = format!("{}\u{200b}", left.text).into();
        }
    }
}

/// How far the installation of Ollama is.
fn setup_card(setup: &Setup) -> Element<'_, Message> {
    let percent = setup.progress.map(|p| format!("{:.0}%", p * 100.0));
    let words = column![
        row![
            text(format!("{}…", setup.step)).size(14).font(theme::BOLD),
            space().width(Fill),
        ]
        .push(percent.map(|p| text(p).size(13).color(theme::light()))),
        progress_bar(0.0..=1.0, setup.progress.unwrap_or(0.0))
            .girth(6)
            .style(theme::progress),
        text("This is the official Ollama from ollama.com. It can take a few minutes.")
            .size(12)
            .color(theme::muted()),
    ]
    .spacing(8);
    container(
        container(words)
            .padding(16)
            .width(Fill)
            .style(theme::outlined(theme::panel(), theme::line(), 14.0)),
    )
    .padding(iced::padding::bottom(10))
    .into()
}

fn notice_card<'a>(notice: &'a Notice, copied: Option<&str>) -> Element<'a, Message> {
    let mut buttons = row![].spacing(8).align_y(Center);
    let install = match notice.failure.problem {
        Problem::NotInstalled => Some("Install Ollama"),
        Problem::NeedsUpdate => Some("Update Ollama"),
        _ => None,
    };
    if let Some(label) = install {
        buttons = buttons.push(
            button(text(label).size(13))
                .padding([7, 12])
                .style(theme::choice(true))
                .on_press(Message::InstallOllama),
        );
        if notice.failure.command.is_some() {
            // It didn't work from here, so the website is the next best way.
            buttons = buttons.push(
                button(text("Open the website").size(13))
                    .padding([7, 12])
                    .style(theme::outline)
                    .on_press(Message::OpenLink(setup::DOWNLOAD_PAGE.to_owned())),
            );
        }
    } else if let Some(retry) = &notice.retry {
        let label = match (notice.failure.problem, retry) {
            (Problem::RamWarning, _) => "Load anyway".to_owned(),
            (Problem::NotRunning, _) => "Start Ollama".to_owned(),
            (_, Retry::Pictures) => "Show models that can see".to_owned(),
            (_, Retry::Use(model)) => format!("Use {}", short_name(&model.name)),
            _ => "Try again".to_owned(),
        };
        buttons = buttons.push(
            button(text(label).size(13))
                .padding([7, 12])
                .style(theme::outline)
                .on_press(Message::Retry),
        );
    }
    if notice.retry != Some(Retry::Models) {
        buttons = buttons.push(icon_button(Icon::Close).on_press(Message::DismissNotice));
    }
    let command = notice.failure.command.as_ref().map(|command| {
        container(
            row![
                text(command).size(13).font(theme::MONO),
                copy_button(command, copied),
            ]
            .spacing(8)
            .align_y(Center),
        )
        .padding(iced::padding::vertical(3).left(12).right(4))
        .style(theme::outlined(theme::black(), theme::line(), 8.0))
    });
    let words = column![
        text(&notice.failure.title).size(14).font(theme::BOLD),
        text(&notice.failure.help)
            .size(13)
            .color(theme::light())
            .wrapping(text::Wrapping::WordOrGlyph),
    ]
    .push(command)
    .spacing(6)
    .width(Fill);
    container(
        container(
            row![Icon::Warning.size(18.0).color(theme::red()), words, buttons]
                .spacing(14)
                .align_y(Center),
        )
        .padding(iced::padding::all(12).left(16))
        .width(Fill)
        .style(theme::outlined(
            theme::panel(),
            theme::red().scale_alpha(0.5),
            14.0,
        )),
    )
    .padding(iced::padding::bottom(10))
    .into()
}

fn composer(app: &App) -> Element<'_, Message> {
    let input = text_editor(&app.input)
        .id(INPUT)
        .placeholder(if app.editing.is_some() {
            "Change your message"
        } else {
            "Write a message"
        })
        .on_action(Message::Input)
        .key_binding(|press| {
            let enter = press.key == Key::Named(Named::Enter);
            let focused = matches!(press.status, text_editor::Status::Focused { .. });
            if enter && focused && !press.modifiers.shift() {
                Some(text_editor::Binding::Custom(Message::Send))
            } else {
                text_editor::Binding::from_key_press(press)
            }
        })
        .size(16)
        .line_height(1.5)
        .padding(iced::padding::vertical(16).left(54).right(62))
        .min_height(24)
        .max_height(180)
        .height(Shrink)
        .wrapping(text::Wrapping::WordOrGlyph)
        .style(theme::editor);

    let round = |icon: Icon| {
        button(container(icon.size(16.0)).center(Fill))
            .padding(0)
            .width(36)
            .height(36)
            .style(theme::send)
    };
    let action = if app.job.is_some() {
        round(Icon::Stop).on_press(Message::Stop)
    } else {
        let something =
            !app.input.text().trim().is_empty() || !app.pending.is_empty() || !app.kept.is_empty();
        let ready = something && !app.is_starting() && app.reading == 0;
        round(Icon::ArrowUp).on_press_maybe(ready.then_some(Message::Send))
    };
    let action = hint(
        app,
        action,
        Hint::new(if app.job.is_some() { "stop" } else { "send" }),
    );
    let action = container(action)
        .align_x(Right)
        .align_bottom(Fill)
        .width(Fill)
        .padding(10);

    let clip = button(container(Icon::Attach.size(17.0)).center(Fill))
        .padding(0)
        .width(36)
        .height(36)
        .style(theme::ghost_muted)
        .on_press(Message::PickFiles(None));
    // The hint would cover the files that were just added.
    let clip = if app.pending.is_empty() && app.reading == 0 {
        tip_above(
            clip,
            format!("Add documents or pictures  ·  {SHORTCUT_KEY} + O"),
        )
    } else {
        clip.into()
    };
    let clip = hint(app, clip, Hint::new("attach"));
    let attach = container(clip).align_bottom(Fill).padding(10);

    let editing = app.editing.map(|_| {
        row![
            Icon::Pencil.size(12.0).color(theme::muted()),
            text("Sending replaces your old message and everything after it.")
                .size(12)
                .color(theme::muted()),
            button(text("Cancel").size(12))
                .padding([3, 9])
                .style(theme::link)
                .on_press(Message::StopEditing),
        ]
        .spacing(8)
        .align_y(Center)
    });
    column![]
        .push(editing)
        .push(new_files(app))
        .push(stack![hint(app, input, Hint::new("input")), attach, action])
        .push(pickers(app))
        .push(suggestions(app))
        .spacing(8)
        .padding(iced::padding::bottom(14))
        .into()
}

/// The files that will be sent with the message.
fn new_files(app: &App) -> Option<Element<'_, Message>> {
    if app.pending.is_empty() && app.kept.is_empty() && app.reading == 0 {
        return None;
    }
    let kept = app
        .kept
        .iter()
        .enumerate()
        .map(|(i, file)| file_chip(file.kind, &file.name, Some(Message::RemoveKept(i))));
    let pending = app.pending.iter().enumerate().map(|(i, file)| {
        let remove = Message::RemovePending(i);
        match &file.thumbnail {
            Some(picture) => stack![
                image(picture.clone()).height(72),
                container(
                    icon_button(Icon::Close)
                        .width(22)
                        .height(22)
                        .style(theme::outline)
                        .on_press(remove)
                )
                .align_right(Fill)
                .padding(3)
            ]
            .into(),
            None => file_chip(file.contents.kind, &file.name, Some(remove)),
        }
    });
    let reading = (app.reading > 0).then(|| {
        text("Reading the file…")
            .size(13)
            .color(theme::muted())
            .into()
    });
    Some(
        iced::widget::Row::with_children(kept.chain(pending).chain(reading))
            .spacing(8)
            .align_y(Center)
            .wrap()
            .into(),
    )
}

fn pickers(app: &App) -> Element<'_, Message> {
    let (mode, tone) = mode_and_tone(app);
    let model: Element<'_, Message> = match (&app.job, &app.models) {
        // The model can't be changed while it works.
        (Some(job), _) if job.phase == Phase::Loading && job.chat.is_none() => {
            let seconds = job.started.elapsed().as_secs();
            let name = short_name(&job.model.name);
            fixed(format!("Loading model {name}…  {seconds} s")).into()
        }
        (Some(job), _) => fixed(job.model.to_string()).into(),
        (None, Models::Unknown) => fixed("Looking for models…".to_owned()).into(),
        (None, Models::Starting) => {
            let seconds = app
                .server
                .as_ref()
                .map_or(0, |s| s.started.elapsed().as_secs());
            fixed(format!("Starting Ollama…  {seconds} s")).into()
        }
        (None, Models::Offline) => fixed("Ollama is not running".to_owned()).into(),
        (None, Models::Ready(models)) if models.is_empty() => {
            labelled(Icon::Download, "Get a model")
                .style(theme::outline)
                .on_press(Message::ShowModels(mode.into()))
                .into()
        }
        (None, Models::Ready(models)) => {
            // Models that suit the mode come first.
            let models = catalog::best_first(models, mode);
            // In a narrow window the long name gives way, not the other menus.
            let width = if app.is_narrow() { Fill } else { Shrink };
            dropdown(models, app.model().cloned(), Message::PickModel)
                .width(width)
                .style(theme::picker)
                .placeholder("Choose a model")
                .on_open(Message::FindModels)
                .into()
        }
    };

    // The tone belongs to the whole chat, so it can only be picked before the first message.
    let tone: Element<'_, Message> = if matches!(app.page, Page::Chat(_)) {
        tooltip(
            fixed_with(Some(Icon::Lock), tone.to_string()),
            container(text("The tone stays the same for the whole chat").size(12))
                .padding([6, 10])
                .style(theme::floating),
            tooltip::Position::Top,
        )
        .gap(4)
        .into()
    } else {
        let mut choices: Vec<_> = Tone::built_in()
            .chain(app.settings.custom_tones.iter().cloned())
            .map(ToneChoice::Tone)
            .collect();
        choices.push(ToneChoice::WriteOwn);
        dropdown(
            choices,
            Some(ToneChoice::Tone(tone.clone())),
            Message::PickTone,
        )
        .style(theme::picker)
        .into()
    };

    let think = app.model().filter(|m| app.thinks(&m.name)).map(|_| {
        let button = tip(
            button(
                row![Icon::Brain.size(13.0), text("Think").size(13)]
                    .spacing(7)
                    .align_y(Center),
            )
            .padding([7, 12])
            .style(theme::toggle(app.settings.think))
            .on_press(Message::ToggleThink),
            "The model thinks before it answers. Better for maths and hard questions, but much \
             slower."
                .to_owned(),
        );
        hint(app, button, Hint::new("think"))
    });
    let modes = dropdown(Mode::ALL.to_vec(), Some(mode), Message::PickMode).style(theme::picker);
    let about_model = match (&app.models, app.model(), app.room()) {
        (Models::Ready(models), ..) if models.is_empty() => Hint::new("no_model"),
        // It also tells how well this one runs here.
        (_, Some(model), Some(room)) => {
            let needs = catalog::memory_needed(model.size, app.client.context);
            let name = short_name(&model.name);
            Hint::with(
                "model_menu",
                format!(
                    "{name} needs {} of memory. {}",
                    bytes(needs),
                    room.fit(needs).explain()
                ),
            )
        }
        (Models::Offline, ..) => Hint::new("offline"),
        _ => Hint::new("model_menu"),
    };
    let locked = matches!(app.page, Page::Chat(_));
    row![
        hint(app, model, about_model),
        think,
        (!app.is_narrow()).then(|| space().width(Fill)),
        hint(app, modes, Hint::new("mode")),
        hint(
            app,
            tone,
            Hint::new(if locked { "tone_locked" } else { "tone" })
        ),
    ]
    .spacing(8)
    .align_y(Center)
    .into()
}

/// Other models that suit the mode better than the one that is picked.
fn suggestions(app: &App) -> Option<Element<'_, Message>> {
    let (mode, _) = mode_and_tone(app);
    let current = app.model()?;
    // On an empty page there are other things to look at, and a model for everything is fine.
    if catalog::category(&current.name) == mode || mode == Mode::Normal {
        return None;
    }
    let suits = |m: &&Model| catalog::category(&m.name) == mode;
    let mut line = row![].spacing(8).align_y(Center);
    let mut found = app.models().iter().filter(suits).take(3).peekable();
    if found.peek().is_none() {
        line = line.push(
            button(text("Get a model for this mode").size(12))
                .padding([4, 10])
                .style(theme::link)
                .on_press(Message::ShowModels(mode.into())),
        );
    } else {
        let label = format!("Good for {mode}:");
        line = line.push(text(label).size(12).color(theme::muted()));
        for model in found {
            let pick = Message::PickModel(model.clone());
            line = line.push(
                button(text(short_name(&model.name)).size(12))
                    .padding([4, 10])
                    .style(theme::link)
                    .on_press_maybe(app.job.is_none().then_some(pick)),
            );
        }
    }
    Some(line.into())
}

/// Looks like a dropdown but can't be opened.
fn fixed<'a>(label: String) -> container::Container<'a, Message> {
    fixed_with(None, label)
}

fn fixed_with<'a>(icon: Option<Icon>, label: String) -> container::Container<'a, Message> {
    container(
        row![]
            .push(icon.map(|i| i.size(12.0)))
            .push(text(label).size(13))
            .spacing(7)
            .align_y(Center),
    )
    .padding([7, 12])
    .style(|theme: &Theme| container::Style {
        text_color: Some(theme::muted()),
        ..theme::outlined(theme::black(), theme::hover(), 10.0)(theme)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_greeting_fits_the_time() {
        assert_eq!(greeting(8), "Good morning");
        assert_eq!(greeting(12), "Good afternoon");
        assert_eq!(greeting(23), "Good evening");
        assert_eq!(greeting(2), "Good evening");
    }

    #[test]
    fn code_after_a_bracket_becomes_its_own_word() {
        let content = markdown::Content::parse("the reverse (`word`), and `x` or **y**, ok");
        let markdown::Item::Paragraph(text) = &content.items()[0] else {
            panic!("not a paragraph");
        };
        let mut spans = text.spans(markdown_settings(16).style).to_vec();
        separate_styles(&mut spans);
        let all: String = spans.iter().map(|s| s.text.as_ref()).collect();
        assert_eq!(all, "the reverse (\u{200b}word), and x or y, ok");
    }
}
