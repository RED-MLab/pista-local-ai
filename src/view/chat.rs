//! The main area: messages, the input and the pickers below it.

use super::{dialog::dropdown, icon_button, labelled};
use crate::{
    app::{App, Message, Page, ToneChoice},
    catalog,
    chat::{INPUT, Job, MESSAGES, Models, Notice, Phase, Retry},
    ollama::{Model, Problem, short_name},
    prompt::{Mode, Tone, shorten},
    setup::{self, Setup},
    store::{self, Id, Role},
    system,
    theme::{self, Icon},
    widget::smooth,
};
use iced::{
    Center, Element, Fill, FillPortion, Right, Shrink, Theme,
    keyboard::{Key, key::Named},
    widget::{
        button, center, column, container, markdown, progress_bar, rich_text, right, row, rule,
        scrollable, space, stack, text, text_editor, tooltip,
    },
};

pub fn view(app: &App) -> Element<'_, Message> {
    let body = match app.page {
        Page::New => welcome(app),
        Page::Chat(id) => messages(app, id),
        Page::Group(id) => group(app, id),
        Page::Models => super::models::view(app),
    };
    // There is always something in the notice's place, so that the input stays the same widget
    // and keeps its focus.
    let notice = match (&app.setup, &app.notice) {
        (Some(setup), _) => centered(app, setup_card(setup)),
        (None, Some(notice)) => centered(app, notice_card(notice, app.copied.as_deref())),
        (None, None) => space().into(),
    };
    let composer = match app.page {
        Page::Models => space().into(),
        _ => centered(app, composer(app)),
    };
    column![header(app), body, notice, composer]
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

fn chip<'a>(icon: Icon, label: String) -> container::Container<'a, Message> {
    container(
        row![icon.size(12.0), text(label).size(12)]
            .spacing(6)
            .align_y(Center),
    )
    .padding([4, 10])
    .style(|theme: &Theme| container::Style {
        text_color: Some(theme::LIGHT),
        ..theme::outlined(theme::PANEL, theme::LINE, 12.0)(theme)
    })
}

/// The chat's name, its mode and its tone.
fn header(app: &App) -> Element<'_, Message> {
    let mut line = row![].spacing(8).align_y(Center);
    if app.settings.sidebar_hidden {
        line = line
            .push(super::sidebar::toggle())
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
        if let Some(group) = chat.group.and_then(|g| app.group(g)) {
            line = line.push(chip(Icon::Folder, shorten(&group.name, 18)));
        }
        line = line
            .push(chip(mode_icon(chat.mode), chat.mode.to_string()))
            .push(chip(Icon::Lock, chat.tone.to_string()));
    }
    let line = container(line).padding([0, 20]).center_y(51).width(Fill);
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
        .style(theme::outlined(theme::SIDEBAR, theme::ORANGE, 16.0));
    let mut lines = column![
        mark,
        space().height(6),
        text(hello).size(32).font(theme::BOLD).center(),
        text("What can I help you with?")
            .size(16)
            .color(theme::LIGHT)
            .center(),
        text(about).size(14).color(theme::MUTED).center(),
    ]
    .spacing(12)
    .align_x(Center);
    if let Some(group) = app.draft.group.and_then(|g| app.group(g)) {
        lines = lines.push(
            container(
                row![
                    Icon::Folder.size(13.0),
                    text(format!("In {}", shorten(&group.name, 30))).size(13),
                    icon_button(Icon::Close)
                        .width(22)
                        .height(22)
                        .on_press(Message::LeaveGroup),
                ]
                .spacing(8)
                .align_y(Center),
            )
            .padding(iced::padding::all(4).left(12))
            .style(theme::outlined(theme::PANEL, theme::LINE, 14.0)),
        );
    }
    center(lines).padding(24).into()
}

fn greeting(hour: u32) -> &'static str {
    match hour {
        5..12 => "Good morning",
        12..18 => "Good afternoon",
        _ => "Good evening",
    }
}

/// A group's own page, with all its chats.
fn group(app: &App, id: Id) -> Element<'_, Message> {
    let name = app.group(id).map_or("", |g| g.name.as_str());
    let chats: Vec<_> = app.chats_in(Some(id)).collect();
    let count = match chats.len() {
        0 => "No chats yet. Write a message below to start one here.".to_owned(),
        1 => "1 chat".to_owned(),
        n => format!("{n} chats"),
    };
    let mut list = column![
        row![
            Icon::Folder.size(22.0),
            text(name).size(24).font(theme::BOLD),
            space().width(Fill),
            labelled(Icon::Plus, "New chat")
                .style(theme::outline)
                .on_press(Message::NewChat),
        ]
        .spacing(12)
        .align_y(Center),
        text(count).size(13).color(theme::MUTED),
        space().height(8),
    ]
    .spacing(8);
    for chat in chats {
        list = list.push(
            button(
                row![
                    mode_icon(chat.mode).size(14.0).color(theme::MUTED),
                    container(
                        text(shorten(&chat.title, 80))
                            .size(14)
                            .wrapping(text::Wrapping::None)
                    )
                    .width(Fill)
                    .clip(true),
                    text(chat.mode.to_string()).size(12).color(theme::MUTED),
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
    scroll(centered(app, container(list).padding([20, 0])))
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
                    reply(app, message, content, writing)
                }
                _ => question(&message.content),
            });
        }
    }
    if let Some(job) = job.filter(|j| j.phase != Phase::Writing) {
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

fn question(content: &str) -> Element<'_, Message> {
    let bubble = container(
        text(content)
            .size(16)
            .line_height(1.5)
            .wrapping(text::Wrapping::WordOrGlyph),
    )
    .padding([12, 18])
    .style(theme::filled(theme::HOVER, 20.0));
    // At most four fifths of the line, on the right.
    row![
        space().width(FillPortion(1)),
        right(bubble).width(FillPortion(4))
    ]
    .into()
}

fn reply<'a>(
    app: &'a App,
    message: &'a store::Message,
    content: &'a markdown::Content,
    writing: bool,
) -> Element<'a, Message> {
    let viewer = Viewer {
        copied: app.copied.as_deref(),
    };
    let body = markdown::view_with(content.items(), markdown_settings(), &viewer);
    if writing {
        return container(body).width(Fill).into();
    }
    let mut facts = Vec::new();
    if let Some(speed) = message.tokens_per_second {
        facts.push(format!("{speed:.1} tokens/s"));
    }
    facts.extend(message.model.as_deref().map(short_name));
    facts.extend(message.note.clone());
    let footer = row![
        copy_button(&message.content, viewer.copied),
        text(facts.join("  ·  ")).size(12).color(theme::MUTED),
    ]
    .spacing(6)
    .align_y(Center);
    column![body, footer].spacing(10).width(Fill).into()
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
    text(label).size(14).color(theme::MUTED).into()
}

fn markdown_settings() -> markdown::Settings {
    let style = markdown::Style {
        font: theme::UI,
        inline_code_highlight: markdown::Highlight {
            background: theme::HOVER.into(),
            border: iced::border::rounded(5),
        },
        inline_code_padding: iced::padding::horizontal(2).vertical(1),
        inline_code_color: theme::WHITE,
        inline_code_font: theme::MONO,
        code_block_font: theme::MONO,
        link_color: theme::WHITE,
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
        ..markdown::Settings::with_text_size(16, style)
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
            text(language).size(12).color(theme::MUTED),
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
        .style(theme::outlined(theme::SIDEBAR, theme::LINE, 12.0))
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
        .push(percent.map(|p| text(p).size(13).color(theme::LIGHT))),
        progress_bar(0.0..=1.0, setup.progress.unwrap_or(0.0))
            .girth(6)
            .style(theme::progress),
        text("This is the official installer from ollama.com. It can take a few minutes.")
            .size(12)
            .color(theme::MUTED),
    ]
    .spacing(8);
    container(
        container(words)
            .padding(16)
            .width(Fill)
            .style(theme::outlined(theme::PANEL, theme::LINE, 14.0)),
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
            (Problem::RamWarning, _) => "Load anyway",
            (Problem::NotRunning, _) => "Start Ollama",
            _ => "Try again",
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
        .style(theme::outlined(theme::BLACK, theme::LINE, 8.0))
    });
    let words = column![
        text(&notice.failure.title).size(14).font(theme::BOLD),
        text(&notice.failure.help)
            .size(13)
            .color(theme::LIGHT)
            .wrapping(text::Wrapping::WordOrGlyph),
    ]
    .push(command)
    .spacing(6)
    .width(Fill);
    container(
        container(
            row![Icon::Warning.size(18.0).color(theme::RED), words, buttons]
                .spacing(14)
                .align_y(Center),
        )
        .padding(iced::padding::all(12).left(16))
        .width(Fill)
        .style(theme::outlined(
            theme::PANEL,
            theme::RED.scale_alpha(0.5),
            14.0,
        )),
    )
    .padding(iced::padding::bottom(10))
    .into()
}

fn composer(app: &App) -> Element<'_, Message> {
    let input = text_editor(&app.input)
        .id(INPUT)
        .placeholder("Write a message")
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
        .padding(iced::padding::vertical(16).left(20).right(62))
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
        let ready = !app.input.text().trim().is_empty() && !app.is_starting();
        round(Icon::ArrowUp).on_press_maybe(ready.then_some(Message::Send))
    };
    let action = container(action)
        .align_x(Right)
        .align_bottom(Fill)
        .width(Fill)
        .padding(10);

    column![stack![input, action], pickers(app)]
        .push(suggestions(app))
        .spacing(8)
        .padding(iced::padding::bottom(14))
        .into()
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
            dropdown(models, app.model().cloned(), Message::PickModel)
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

    row![
        model,
        space().width(Fill),
        dropdown(Mode::ALL.to_vec(), Some(mode), Message::PickMode).style(theme::picker),
        tone,
    ]
    .spacing(8)
    .align_y(Center)
    .into()
}

/// Other models that suit the mode better than the one that is picked.
fn suggestions(app: &App) -> Option<Element<'_, Message>> {
    let (mode, _) = mode_and_tone(app);
    let current = app.model()?;
    if catalog::category(&current.name) == mode {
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
        line = line.push(text(label).size(12).color(theme::MUTED));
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
        text_color: Some(theme::MUTED),
        ..theme::outlined(theme::BLACK, theme::HOVER, 10.0)(theme)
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
        let mut spans = text.spans(markdown_settings().style).to_vec();
        separate_styles(&mut spans);
        let all: String = spans.iter().map(|s| s.text.as_ref()).collect();
        assert_eq!(all, "the reverse (\u{200b}word), and x or y, ok");
    }
}
