//! The state of the app and everything that can change it.

use crate::{
    chat::{Conversation, INPUT, Job, Models, Notice, Phase, Retry},
    ollama::{self, Client, Event, Failure, Model},
    prompt::{Mode, Tone, shorten},
    store::{self, Chat, Group, Id, Settings, Store},
};
use iced::{
    Subscription, Task, keyboard,
    keyboard::key::Named,
    widget::{Id as WidgetId, operation, scrollable, text_editor},
    window,
};
use std::{collections::HashMap, io, time::Duration};

/// The text box for renaming, so that it can be focused.
pub const RENAME: WidgetId = WidgetId::new("rename");
pub const SETTINGS_NAME: WidgetId = WidgetId::new("settings-name");

/// What the main area shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// A new chat that has no messages yet.
    New,
    Chat(Id),
    Group(Id),
}

/// Something in the sidebar that can be renamed or deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Chat(Id),
    Group(Id),
}

/// What a new chat will start with.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub group: Option<Id>,
    pub mode: Mode,
    pub tone: Tone,
}

#[derive(Debug, Clone)]
pub enum Dialog {
    Delete(Item),
    Settings {
        settings: Settings,
        /// The tone being written, before it is added.
        new_tone: String,
    },
}

#[derive(Debug, Clone)]
pub enum Message {
    NewChat,
    Open(Page),
    LeaveGroup,
    ToggleGroup(Id),
    NewGroup,

    OpenMenu(Item),
    CloseMenu,
    Rename(Item),
    RenameInput(String),
    RenameDone,
    AskDelete(Item),
    Delete {
        item: Item,
        with_chats: bool,
    },
    Move {
        chat: Id,
        to: Option<Id>,
    },

    OpenSettings,
    SettingsName(String),
    SettingsMode(Mode),
    SettingsTone(Tone),
    SettingsNewTone(String),
    SettingsAddTone,
    SettingsRemoveTone(Tone),
    SettingsTimeout(Minutes),
    SaveSettings,
    CloseDialog,

    Input(text_editor::Action),
    Send,
    Stop,
    Reply {
        job: u64,
        event: Event,
    },
    Scrolled(scrollable::Viewport),
    GoToEnd,
    ShowEarlier,
    Copy(String),
    CopyDone,
    OpenLink(String),

    PickModel(Model),
    PickMode(Mode),
    PickTone(ToneChoice),
    FindModels,
    ModelsFound(Result<Vec<Model>, Failure>),
    ModelLoaded {
        job: u64,
        result: Result<(), (Failure, Retry)>,
    },
    /// Redraws the seconds while a model loads.
    Tick,

    Retry,
    DismissNotice,
    Escape,
    CloseWindow(window::Id),
    Exit,
}

/// An entry in the tone picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToneChoice {
    Tone(Tone),
    WriteOwn,
}

impl std::fmt::Display for ToneChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToneChoice::Tone(tone) => tone.fmt(f),
            ToneChoice::WriteOwn => f.write_str("Write your own…"),
        }
    }
}

/// How many messages are drawn at first. Drawing a very long chat would be slow.
const SHOWN: usize = 40;

/// A choice in the settings for how long to wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Minutes(pub u64);

impl std::fmt::Display for Minutes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} minute{}", self.0, if self.0 == 1 { "" } else { "s" })
    }
}

pub struct App {
    pub(crate) store: Store,
    pub(crate) settings: Settings,
    pub(crate) groups: Vec<Group>,
    /// Newest first.
    pub(crate) chats: Vec<Chat>,
    pub(crate) page: Page,
    pub(crate) draft: Draft,
    pub(crate) menu: Option<Item>,
    pub(crate) renaming: Option<(Item, String)>,
    pub(crate) dialog: Option<Dialog>,
    pub(crate) notice: Option<Notice>,

    pub(crate) client: Client,
    pub(crate) models: Models,
    /// A model that this app put into RAM, to be taken out when the app closes.
    pub(crate) used_model: Option<String>,
    pub(crate) job: Option<Job>,
    /// How many jobs there have been.
    pub(crate) jobs: u64,
    pub(crate) input: text_editor::Content,
    /// The chat on screen, and the one that gets a reply.
    pub(crate) open_chats: HashMap<Id, Conversation>,
    /// Whether the newest text is visible, so that the page should follow it.
    pub(crate) at_end: bool,
    /// How many of the last messages are drawn.
    pub(crate) shown: usize,
    /// The text that was just copied, to show a tick on its button.
    pub(crate) copied: Option<String>,
}

impl App {
    pub fn start() -> (Self, Task<Message>) {
        Self::with(Store::new(Store::default_dir()), ollama::DEFAULT_URL)
    }

    fn with(store: Store, url: &str) -> (Self, Task<Message>) {
        let loaded = store.load();
        let notice = (!loaded.problems.is_empty()).then(|| {
            Failure::other(
                "Some saved files could not be read",
                format!("They were kept. {}", loaded.problems.join("  ")),
            )
            .into()
        });
        let mut app = App {
            client: Client::new(url, patience(&loaded.settings)),
            models: Models::Unknown,
            used_model: None,
            job: None,
            jobs: 0,
            input: text_editor::Content::new(),
            open_chats: HashMap::new(),
            at_end: true,
            shown: SHOWN,
            copied: None,
            store,
            settings: loaded.settings,
            groups: loaded.groups,
            chats: loaded.chats,
            page: Page::New,
            draft: Draft::default(),
            menu: None,
            renaming: None,
            dialog: None,
            notice,
        };
        let task = Task::batch([app.open(Page::New), app.find_models()]);
        (app, task)
    }

    pub fn title(&self) -> String {
        match self.page {
            Page::Chat(id) => self
                .chat(id)
                .map_or_else(String::new, |c| format!("{} – Local Chat", c.title)),
            _ => "Local Chat".to_owned(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keys = keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, modifiers, .. } => match key.as_ref() {
                keyboard::Key::Named(Named::Escape) => Some(Message::Escape),
                keyboard::Key::Character("n") if modifiers.control() => Some(Message::NewChat),
                _ => None,
            },
            _ => None,
        });
        let mut all = vec![keys, window::close_requests().map(Message::CloseWindow)];
        if matches!(self.models, Models::Offline) {
            all.push(iced::time::every(Duration::from_secs(3)).map(|_| Message::FindModels));
        }
        if self.job.as_ref().is_some_and(|j| j.phase != Phase::Writing) {
            all.push(iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));
        }
        Subscription::batch(all)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::NewChat => {
                let group = self.current_group();
                let task = self.open(Page::New);
                self.draft.group = group;
                return task;
            }
            Message::Open(page) => return self.open(page),
            Message::LeaveGroup => self.draft.group = None,
            Message::ToggleGroup(id) => {
                if let Some(group) = self.groups.iter_mut().find(|g| g.id == id) {
                    group.expanded = !group.expanded;
                }
                self.save_groups();
            }
            Message::NewGroup => {
                let id = store::new_id();
                self.groups.push(Group {
                    id,
                    name: "New group".to_owned(),
                    expanded: true,
                });
                self.save_groups();
                return self.rename(Item::Group(id));
            }

            Message::OpenMenu(item) => self.menu = Some(item),
            Message::CloseMenu => self.menu = None,
            Message::Rename(item) => return self.rename(item),
            Message::RenameInput(text) => {
                if let Some((_, name)) = &mut self.renaming {
                    *name = text;
                }
            }
            Message::RenameDone => self.finish_rename(),
            Message::AskDelete(item) => {
                self.menu = None;
                self.dialog = Some(Dialog::Delete(item));
            }
            Message::Delete { item, with_chats } => return self.delete(item, with_chats),
            Message::Move { chat, to } => {
                self.menu = None;
                self.change_chat(chat, |c| c.group = to);
                if let Some(group) = self.groups.iter_mut().find(|g| Some(g.id) == to) {
                    group.expanded = true;
                    self.save_groups();
                }
            }

            Message::OpenSettings => {
                self.dialog = Some(Dialog::Settings {
                    settings: self.settings.clone(),
                    new_tone: String::new(),
                });
                return operation::focus(SETTINGS_NAME);
            }
            Message::SettingsName(name) => self.edit_settings(|s| s.name = name),
            Message::SettingsMode(mode) => self.edit_settings(|s| s.mode = mode),
            Message::SettingsTone(tone) => self.edit_settings(|s| s.tone = tone),
            Message::SettingsTimeout(Minutes(n)) => {
                self.edit_settings(|s| s.timeout_minutes = n);
            }
            Message::SettingsNewTone(text) => {
                if let Some(Dialog::Settings { new_tone, .. }) = &mut self.dialog {
                    *new_tone = text;
                }
            }
            Message::SettingsAddTone => {
                if let Some(Dialog::Settings { settings, new_tone }) = &mut self.dialog {
                    add_tone(settings, &std::mem::take(new_tone));
                }
            }
            Message::SettingsRemoveTone(tone) => self.edit_settings(|s| {
                s.custom_tones.retain(|t| *t != tone);
                if s.tone == tone {
                    s.tone = Tone::default();
                }
            }),
            Message::SaveSettings => {
                if let Some(Dialog::Settings {
                    mut settings,
                    new_tone,
                }) = self.dialog.take()
                {
                    add_tone(&mut settings, &new_tone);
                    settings.name = settings.name.trim().to_owned();
                    self.draft.mode = settings.mode;
                    self.draft.tone = settings.tone.clone();
                    // The model may have been changed while the dialog was open.
                    settings.model = self.settings.model.take();
                    self.client.patience = patience(&settings);
                    self.settings = settings;
                    self.save_settings();
                }
            }
            Message::CloseDialog => self.dialog = None,

            Message::Input(action) => self.input.perform(action),
            Message::Send => return self.send(),
            Message::Stop => self.stop(),
            Message::Reply { job, event } => self.reply(job, event),
            Message::Scrolled(view) => {
                let below =
                    view.content_bounds().height - view.bounds().height - view.absolute_offset().y;
                let at_end = below < 4.0;
                let arrived = at_end && !self.at_end;
                self.at_end = at_end;
                if arrived {
                    // From here on the page follows new text again.
                    return self.go_to_end();
                }
            }
            Message::GoToEnd => return self.go_to_end(),
            Message::ShowEarlier => self.shown += SHOWN,
            Message::Copy(text) => {
                self.copied = Some(text.clone());
                return Task::batch([
                    iced::clipboard::write(text),
                    Task::perform(tokio::time::sleep(Duration::from_millis(1500)), |()| {
                        Message::CopyDone
                    }),
                ]);
            }
            Message::CopyDone => self.copied = None,
            Message::OpenLink(url) => {
                if let Err(e) = open_link(&url) {
                    self.notice =
                        Some(Failure::other("The link could not be opened", e.to_string()).into());
                }
            }

            Message::PickModel(model) => return self.pick_model(model),
            Message::PickMode(mode) => match self.page {
                Page::Chat(id) => self.change_chat(id, |c| c.mode = mode),
                _ => self.draft.mode = mode,
            },
            Message::PickTone(ToneChoice::Tone(tone)) => self.draft.tone = tone,
            Message::PickTone(ToneChoice::WriteOwn) => {
                return self.update(Message::OpenSettings);
            }
            Message::FindModels => return self.find_models(),
            Message::ModelsFound(result) => self.models_found(result),
            Message::ModelLoaded { job, result } => self.model_loaded(job, result),
            Message::Tick => {}

            Message::Retry => return self.retry(),
            Message::DismissNotice => self.notice = None,
            Message::Escape => {
                if self.menu.is_some() {
                    self.menu = None;
                } else if self.renaming.is_some() {
                    self.renaming = None;
                } else {
                    self.dialog = None;
                }
            }
            Message::CloseWindow(_) => {
                self.finish_rename();
                self.stop();
                // Free the RAM, but never keep the window open for long.
                if let Some(model) = self.used_model.take() {
                    let client = self.client.clone();
                    let unload = async move {
                        let limit = Duration::from_secs(2);
                        let _ = tokio::time::timeout(limit, client.unload(&model)).await;
                    };
                    return Task::perform(unload, |()| Message::Exit);
                }
                return iced::exit();
            }
            Message::Exit => return iced::exit(),
        }
        Task::none()
    }

    pub(crate) fn open(&mut self, page: Page) -> Task<Message> {
        self.finish_rename();
        self.menu = None;
        if let Page::Chat(id) = page
            && !self.read_chat(id)
        {
            return Task::none();
        }
        self.draft = Draft {
            group: match page {
                Page::Group(id) => Some(id),
                _ => None,
            },
            mode: self.settings.mode,
            tone: self.settings.tone.clone(),
        };
        self.page = page;
        self.shown = SHOWN;
        self.close_other_chats();
        Task::batch([operation::focus(INPUT), self.go_to_end()])
    }

    /// The group that is on screen, or that the open chat is in.
    fn current_group(&self) -> Option<Id> {
        match self.page {
            Page::New => self.draft.group,
            Page::Chat(id) => self.chat(id)?.group,
            Page::Group(id) => Some(id),
        }
    }

    fn rename(&mut self, item: Item) -> Task<Message> {
        self.finish_rename();
        self.menu = None;
        self.renaming = self.name(item).map(|name| (item, name.to_owned()));
        Task::batch([operation::focus(RENAME), operation::select_all(RENAME)])
    }

    fn finish_rename(&mut self) {
        let Some((item, name)) = self.renaming.take() else {
            return;
        };
        let name = name.trim().to_owned();
        if name.is_empty() || self.name(item) == Some(&name) {
            return;
        }
        match item {
            Item::Chat(id) => self.change_chat(id, |c| c.title = name),
            Item::Group(id) => {
                if let Some(group) = self.groups.iter_mut().find(|g| g.id == id) {
                    group.name = name;
                }
                self.save_groups();
            }
        }
    }

    fn delete(&mut self, item: Item, with_chats: bool) -> Task<Message> {
        self.dialog = None;
        self.renaming = None;
        let (group, chats): (_, Vec<Id>) = match item {
            Item::Chat(id) => (None, vec![id]),
            Item::Group(id) => (Some(id), self.chats_in(Some(id)).map(|c| c.id).collect()),
        };
        for id in chats {
            if group.is_some() && !with_chats {
                self.change_chat(id, |c| c.group = None);
            } else {
                if self.job.as_ref().is_some_and(|j| j.chat == Some(id)) {
                    self.stop();
                }
                let result = self.store.delete_chat(id);
                if self.report("delete the chat", result) {
                    self.chats.retain(|c| c.id != id);
                }
            }
        }
        if let Some(id) = group {
            self.groups.retain(|g| g.id != id);
            self.save_groups();
        }
        let gone = match self.page {
            Page::New => self.draft.group.is_some() && self.draft.group == group,
            Page::Chat(id) => self.chat(id).is_none(),
            Page::Group(id) => Some(id) == group,
        };
        if gone {
            return self.open(Page::New);
        }
        Task::none()
    }

    /// Changes a chat's details and saves them. The messages stay the same.
    fn change_chat(&mut self, id: Id, change: impl FnOnce(&mut Chat)) {
        let Some(chat) = self.chats.iter_mut().find(|c| c.id == id) else {
            return;
        };
        change(chat);
        if self.open_chats.contains_key(&id) {
            self.save_chat(id);
            return;
        }
        let result = self
            .store
            .messages(id)
            .and_then(|messages| self.store.save_chat(chat, &messages));
        self.report("save the chat", result);
    }

    fn edit_settings(&mut self, edit: impl FnOnce(&mut Settings)) {
        if let Some(Dialog::Settings { settings, .. }) = &mut self.dialog {
            edit(settings);
        }
    }

    pub(crate) fn save_settings(&mut self) {
        let result = self.store.save_settings(&self.settings);
        self.report("save the settings", result);
    }

    pub(crate) fn save_groups(&mut self) {
        let result = self.store.save_groups(&self.groups);
        self.report("save the groups", result);
    }

    /// Shows a problem with a file. Returns whether everything went well.
    pub(crate) fn report(&mut self, action: &str, result: io::Result<()>) -> bool {
        match result {
            Ok(()) => true,
            Err(e) => {
                self.notice = Some(
                    Failure::other(
                        format!("Could not {action}"),
                        format!("{e}. Check that the disk is not full."),
                    )
                    .into(),
                );
                false
            }
        }
    }

    pub(crate) fn chat(&self, id: Id) -> Option<&Chat> {
        self.chats.iter().find(|c| c.id == id)
    }

    pub(crate) fn group(&self, id: Id) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub(crate) fn chats_in(&self, group: Option<Id>) -> impl Iterator<Item = &Chat> {
        self.chats.iter().filter(move |c| c.group == group)
    }

    pub(crate) fn name(&self, item: Item) -> Option<&str> {
        match item {
            Item::Chat(id) => self.chat(id).map(|c| c.title.as_str()),
            Item::Group(id) => self.group(id).map(|g| g.name.as_str()),
        }
    }
}

/// Saves a tone the user wrote and selects it.
fn add_tone(settings: &mut Settings, text: &str) {
    let text = shorten(text, 300);
    if text.is_empty() {
        return;
    }
    let tone = Tone(text);
    if !tone.is_built_in() && !settings.custom_tones.contains(&tone) {
        settings.custom_tones.push(tone.clone());
    }
    settings.tone = tone;
}

fn patience(settings: &Settings) -> Duration {
    Duration::from_secs(settings.timeout_minutes.max(1) * 60)
}

/// Opens a link from a reply in the user's own browser. Only web links are allowed.
fn open_link(url: &str) -> io::Result<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(io::Error::other("Only web links can be opened."));
    }
    let mut opener = std::process::Command::new("xdg-open").arg(url).spawn()?;
    std::thread::spawn(move || opener.wait());
    Ok(())
}
