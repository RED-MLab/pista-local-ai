//! The state of the app and everything that can change it.

use crate::{
    catalog::Shelf,
    chat::{Conversation, INPUT, Job, MESSAGES, Models, Notice, Phase, Retry},
    downloads::Download,
    ollama::{self, Client, Event, Failure, Model, PullEvent},
    prompt::{Mode, Tone, shorten},
    server::{self, Server},
    setup::{self, Setup},
    store::{self, Chat, Group, Id, Settings, Store, Width},
    system::{self, Computer, Correction, Ram, Room},
};
use iced::{
    Subscription, Task, keyboard,
    keyboard::key::Named,
    widget::{Id as WidgetId, operation, scrollable, text_editor},
    window,
};
use std::{collections::HashMap, io, path::PathBuf, time::Duration};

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
    /// Installing and deleting models.
    Models,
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
    DeleteModel(Model),
    /// A model is still downloading while the user closes the app.
    Quit,
    Settings {
        settings: Settings,
        /// The tone being written, before it is added.
        new_tone: String,
    },
}

#[derive(Debug, Clone)]
pub enum Message {
    ToggleSidebar,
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
    SettingsWidth(Width),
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
    ShowModels(Shelf),
    SearchModels(String),
    /// Shows or hides the versions of a model.
    ToggleFamily(&'static str),
    Install(String),
    InstallOllama,
    Setup(setup::Event),
    SetupSettled,
    ComputerFound(Computer),
    EditHardware,
    HardwareRam(String),
    HardwareVram(String),
    SaveHardware,
    Pull {
        number: u64,
        event: PullEvent,
    },
    CancelDownload(u64),
    AskDeleteModel(Model),
    DeleteModel(String),
    ModelDeleted(Result<(), Failure>),
    PickMode(Mode),
    PickTone(ToneChoice),
    FindModels,
    ModelsFound(Result<Vec<Model>, Failure>),
    ModelLoaded {
        job: u64,
        result: Result<(), (Failure, Retry)>,
    },
    /// Redraws the seconds while a model loads, and the free RAM.
    Tick,

    Retry,
    DismissNotice,
    Escape,
    CloseWindow(window::Id),
    Quit,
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
    /// Ollama, if this app started it.
    pub(crate) server: Option<Server>,
    /// Whether the app should start Ollama if it doesn't answer.
    pub(crate) may_start: bool,
    pub(crate) find_ollama: fn() -> Option<PathBuf>,
    /// A model that this app put into RAM, to be taken out when the app closes.
    pub(crate) used_model: Option<String>,
    pub(crate) job: Option<Job>,
    pub(crate) downloads: Vec<Download>,
    /// Set while Ollama is being installed.
    pub(crate) setup: Option<Setup>,
    /// The models that the Models page shows.
    pub(crate) shelf: Shelf,
    pub(crate) model_search: String,
    /// The model whose versions are shown.
    pub(crate) family: Option<&'static str>,
    pub(crate) computer: Option<Computer>,
    /// The RAM and the graphics memory, while the user types them in.
    pub(crate) hardware: Option<(String, String)>,
    /// Read again every few seconds while the Models page is open.
    pub(crate) ram: Option<Ram>,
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
        let (mut app, task) = Self::with(Store::new(Store::default_dir()), ollama::DEFAULT_URL);
        app.may_start = true;
        (app, task)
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
            client: Client::new(url, Duration::from_secs(60)),
            models: Models::Unknown,
            server: None,
            may_start: false,
            find_ollama: server::find,
            used_model: None,
            job: None,
            downloads: Vec::new(),
            setup: None,
            shelf: loaded.settings.mode.into(),
            model_search: String::new(),
            family: None,
            computer: None,
            hardware: None,
            ram: system::ram(),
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
        app.set_up_client();
        let look = async {
            let computer = tokio::task::spawn_blocking(Computer::look).await;
            computer.unwrap_or_default()
        };
        let task = Task::batch([
            app.open(Page::New),
            app.find_models(),
            Task::perform(look, Message::ComputerFound),
        ]);
        (app, task)
    }

    pub fn title(&self) -> String {
        match self.page {
            Page::Chat(id) => self
                .chat(id)
                .map_or_else(String::new, |c| format!("{} – Pista Local AI", c.title)),
            _ => "Pista Local AI".to_owned(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        // This also hears keys that a focused text box used, so Escape always works at once.
        let keys = iced::event::listen_with(|event, _, _| match event {
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                match key.as_ref() {
                    keyboard::Key::Named(Named::Escape) => Some(Message::Escape),
                    keyboard::Key::Character("n") if modifiers.control() => Some(Message::NewChat),
                    keyboard::Key::Character("b") if modifiers.control() => {
                        Some(Message::ToggleSidebar)
                    }
                    _ => None,
                }
            }
            _ => None,
        });
        let mut all = vec![keys, window::close_requests().map(Message::CloseWindow)];
        let look_again = match self.models {
            Models::Offline => Some(Duration::from_secs(3)),
            Models::Starting => Some(Duration::from_millis(400)),
            _ => None,
        };
        if let Some(time) = look_again {
            all.push(iced::time::every(time).map(|_| Message::FindModels));
        }
        if self.job.as_ref().is_some_and(|j| j.phase != Phase::Writing) {
            all.push(iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));
        }
        if self.page == Page::Models {
            all.push(iced::time::every(Duration::from_secs(3)).map(|_| Message::Tick));
        }
        Subscription::batch(all)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleSidebar => {
                self.settings.sidebar_hidden = !self.settings.sidebar_hidden;
                self.save_settings();
            }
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
            Message::SettingsWidth(width) => self.edit_settings(|s| s.width = width),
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
                    // These may have been changed while the dialog was open.
                    settings.model = self.settings.model.take();
                    settings.sidebar_hidden = self.settings.sidebar_hidden;
                    settings.hardware = self.settings.hardware;
                    self.settings = settings;
                    self.set_up_client();
                    self.save_settings();
                    return operation::focus(INPUT);
                }
            }
            Message::CloseDialog => {
                self.dialog = None;
                return operation::focus(INPUT);
            }

            Message::Input(action) => self.input.perform(action),
            Message::Send => return self.send(),
            Message::Stop => self.stop(),
            Message::Reply { job, event } => self.reply(job, event),
            Message::Scrolled(view) => {
                if !matches!(self.page, Page::Chat(_)) {
                    return Task::none();
                }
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
                if let Err(e) = system::open_link(&url) {
                    self.notice =
                        Some(Failure::other("The link could not be opened", e.to_string()).into());
                }
            }

            Message::PickModel(model) => {
                return Task::batch([self.pick_model(model), operation::focus(INPUT)]);
            }
            Message::ShowModels(shelf) => {
                self.shelf = shelf;
                self.model_search.clear();
                if self.page != Page::Models {
                    return self.open(Page::Models);
                }
            }
            Message::SearchModels(text) => self.model_search = text,
            Message::ToggleFamily(name) => {
                self.family = (self.family != Some(name)).then_some(name);
            }
            Message::Install(tag) => {
                self.model_search.clear();
                return self.install(tag);
            }
            Message::InstallOllama => return self.install_ollama(),
            Message::Setup(event) => return self.setup_event(event),
            Message::SetupSettled => return self.setup_settled(),
            Message::ComputerFound(computer) => {
                self.computer = Some(computer);
                self.set_up_client();
            }
            Message::EditHardware => {
                let show = |gb: Option<f64>| gb.map_or_else(String::new, |gb| gb.to_string());
                let Correction { ram_gb, vram_gb } = self.settings.hardware;
                self.hardware = match self.hardware {
                    Some(_) => None,
                    None => Some((show(ram_gb), show(vram_gb))),
                };
            }
            Message::HardwareRam(text) => {
                if let Some((ram, _)) = &mut self.hardware {
                    *ram = text;
                }
            }
            Message::HardwareVram(text) => {
                if let Some((_, vram)) = &mut self.hardware {
                    *vram = text;
                }
            }
            Message::SaveHardware => {
                if let Some((ram, vram)) = self.hardware.take() {
                    self.settings.hardware = Correction {
                        ram_gb: system::parse_gb(&ram).filter(|gb| *gb > 0.0),
                        vram_gb: system::parse_gb(&vram),
                    };
                    self.set_up_client();
                    self.save_settings();
                }
            }
            Message::Pull { number, event } => return self.pulled(number, event),
            Message::CancelDownload(number) => self.cancel_download(number),
            Message::AskDeleteModel(model) => self.dialog = Some(Dialog::DeleteModel(model)),
            Message::DeleteModel(name) => return self.delete_model(name),
            Message::ModelDeleted(result) => return self.model_deleted(result),
            Message::PickMode(mode) => {
                match self.page {
                    Page::Chat(id) => self.change_chat(id, |c| c.mode = mode),
                    _ => self.draft.mode = mode,
                }
                return operation::focus(INPUT);
            }
            Message::PickTone(ToneChoice::Tone(tone)) => {
                self.draft.tone = tone;
                return operation::focus(INPUT);
            }
            Message::PickTone(ToneChoice::WriteOwn) => {
                return self.update(Message::OpenSettings);
            }
            Message::FindModels => return self.find_models(),
            Message::ModelsFound(result) => self.models_found(result),
            Message::ModelLoaded { job, result } => self.model_loaded(job, result),
            Message::Tick => {
                if self.page == Page::Models {
                    self.ram = system::ram();
                }
            }

            Message::Retry => return self.retry(),
            Message::DismissNotice => self.notice = None,
            Message::Escape => {
                if self.menu.is_some() {
                    self.menu = None;
                } else if self.renaming.is_some() {
                    self.renaming = None;
                } else if self.dialog.is_some() {
                    return self.update(Message::CloseDialog);
                }
            }
            Message::CloseWindow(_)
                if !self.downloads.is_empty() && !matches!(self.dialog, Some(Dialog::Quit)) =>
            {
                self.dialog = Some(Dialog::Quit);
            }
            Message::CloseWindow(_) | Message::Quit => {
                self.downloads.clear();
                self.finish_rename();
                self.stop();
                // Models leave the RAM together with an Ollama that this app started.
                if let Some(server) = self.server.take() {
                    return Task::perform(server.stop(), |()| Message::Exit);
                }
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
        if page == Page::Models {
            self.ram = system::ram();
        }
        if matches!(page, Page::Chat(_)) {
            return Task::batch([operation::focus(INPUT), self.go_to_end()]);
        }
        Task::batch([
            operation::focus(INPUT),
            operation::snap_to(MESSAGES, scrollable::RelativeOffset::START),
        ])
    }

    /// The group that is on screen, or that the open chat is in.
    fn current_group(&self) -> Option<Id> {
        match self.page {
            Page::New => self.draft.group,
            Page::Chat(id) => self.chat(id)?.group,
            Page::Group(id) => Some(id),
            Page::Models => None,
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
            Page::Models => false,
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

    /// The memory that models can use on this computer.
    pub(crate) fn room(&self) -> Option<Room> {
        Room::new(self.ram, self.computer.as_ref(), self.settings.hardware)
    }

    /// Applies the settings and the hardware to everything that is sent to Ollama.
    fn set_up_client(&mut self) {
        self.client.patience = Duration::from_secs(self.settings.timeout_minutes.max(1) * 60);
        self.client.vram = self.room().map_or(0, Room::usable_vram);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ollama::Problem, store::Role};

    /// An app with one fake model and its own folder. No tasks run, so Ollama isn't needed.
    fn app() -> (App, Store) {
        let dir = std::env::temp_dir().join(format!("pista-local-ai-app-{}", store::new_id()));
        let store = Store::new(dir);
        let mut app = App::with(store.clone(), "http://localhost:1").0;
        // The result must not depend on this computer.
        app.find_ollama = || Some("ollama".into());
        let model = |name: &str, size| Model {
            name: name.into(),
            size,
            ..Model::default()
        };
        let _ = app.update(Message::ModelsFound(Ok(vec![
            model("big", 9),
            model("small", 1),
        ])));
        (app, store)
    }

    fn send(app: &mut App, text: &str) -> Id {
        app.input = text_editor::Content::with_text(text);
        let _ = app.update(Message::Send);
        match app.page {
            Page::Chat(id) => id,
            page => panic!("no chat was opened: {page:?}"),
        }
    }

    fn event(app: &mut App, event: Event) {
        let job = app.jobs;
        let _ = app.update(Message::Reply { job, event });
    }

    fn answer(app: &mut App, text: &str) {
        event(app, Event::Loaded);
        event(app, Event::Text(text.into()));
        event(
            app,
            Event::Done {
                tokens_per_second: Some(7.5),
                cut_off: false,
            },
        );
    }

    fn new_group(app: &mut App, name: &str) -> Id {
        let _ = app.update(Message::NewGroup);
        let _ = app.update(Message::RenameInput(name.into()));
        let _ = app.update(Message::RenameDone);
        app.groups.last().unwrap().id
    }

    #[test]
    fn a_whole_chat_is_saved() {
        let (mut app, store) = app();
        assert_eq!(
            app.model().unwrap().name,
            "small",
            "the smallest is the safest start"
        );
        let id = send(&mut app, "  Hello there  ");
        assert!(app.job.is_some() && app.input.text().trim().is_empty());
        assert_eq!(
            store.messages(id).unwrap().len(),
            1,
            "saved before the reply"
        );
        answer(&mut app, "**Hi**");
        assert!(app.job.is_none());
        let messages = store.messages(id).unwrap();
        assert_eq!(messages[0].content, "Hello there");
        assert_eq!(messages[1].role, Role::Assistant);
        assert_eq!(messages[1].tokens_per_second, Some(7.5));
        assert_eq!(app.title(), "Hello there – Pista Local AI");
    }

    #[test]
    fn chats_stay_in_their_group_until_moved() {
        let (mut app, store) = app();
        let study = new_group(&mut app, "Study");
        let _ = app.update(Message::Open(Page::Group(study)));
        let first = send(&mut app, "One");
        answer(&mut app, "ok");
        let _ = app.update(Message::NewChat);
        let second = send(&mut app, "Two");
        answer(&mut app, "ok");
        assert_eq!(app.chats_in(Some(study)).count(), 2);

        let _ = app.update(Message::Move {
            chat: first,
            to: None,
        });
        let delete = Message::Delete {
            item: Item::Group(study),
            with_chats: false,
        };
        let _ = app.update(delete);
        let loaded = store.load();
        assert!(loaded.groups.is_empty());
        assert_eq!(loaded.chats.len(), 2);
        assert_eq!(
            store.messages(second).unwrap().len(),
            2,
            "moving keeps the messages"
        );

        let work = new_group(&mut app, "Work");
        let _ = app.update(Message::Move {
            chat: first,
            to: Some(work),
        });
        let _ = app.update(Message::Delete {
            item: Item::Group(work),
            with_chats: true,
        });
        assert_eq!(store.load().chats.len(), 1);
    }

    #[test]
    fn the_request_has_the_name_mode_and_tone_and_the_tone_never_changes() {
        let (mut app, _) = app();
        let _ = app.update(Message::OpenSettings);
        let _ = app.update(Message::SettingsName(" Sara ".into()));
        let _ = app.update(Message::SettingsNewTone("like a pirate".into()));
        let _ = app.update(Message::SaveSettings);
        let _ = app.update(Message::PickMode(Mode::Education));
        let id = send(&mut app, "Hello");
        answer(&mut app, "Ahoy");
        let _ = app.update(Message::PickTone(ToneChoice::Tone(Tone("Formal".into()))));
        let request = app.request(id).unwrap();
        assert_eq!(request.len(), 3);
        for part in ["Sara", "patient tutor", "like a pirate"] {
            assert!(request[0].content.contains(part), "{part} is missing");
        }
        let _ = app.update(Message::PickMode(Mode::Code));
        assert!(app.request(id).unwrap()[0].content.contains("programming"));
    }

    #[test]
    fn stop_keeps_the_text_and_ignores_late_events() {
        let (mut app, store) = app();
        let id = send(&mut app, "Tell me a story");
        event(&mut app, Event::Text("Once".into()));
        let _ = app.update(Message::Stop);
        event(&mut app, Event::Text(" upon".into()));
        let reply = store.messages(id).unwrap().pop().unwrap();
        assert_eq!(
            (reply.content.as_str(), reply.note.as_deref()),
            ("Once", Some("Stopped"))
        );
    }

    #[test]
    fn a_failed_reply_can_be_tried_again() {
        let (mut app, _) = app();
        let id = send(&mut app, "Hello");
        event(&mut app, Event::Text("Hal".into()));
        event(&mut app, Event::Failed(Failure::other("Oops", "")));
        assert!(app.job.is_none() && app.notice.is_some());
        let _ = app.update(Message::Retry);
        assert!(app.job.is_some() && app.notice.is_none());
        assert_eq!(
            app.request(id).unwrap().len(),
            2,
            "the half reply is not sent"
        );
        answer(&mut app, "Hello!");
        assert_eq!(app.open_chats[&id].messages.len(), 2);
    }

    #[test]
    fn replies_go_to_their_own_chat() {
        let (mut app, store) = app();
        let first = send(&mut app, "One");
        answer(&mut app, "1");
        let _ = app.update(Message::NewChat);
        let second = send(&mut app, "Two");
        event(&mut app, Event::Text("2".into()));
        let _ = app.update(Message::Open(Page::Chat(first)));
        event(&mut app, Event::Text("2".into()));
        event(
            &mut app,
            Event::Done {
                tokens_per_second: None,
                cut_off: false,
            },
        );
        assert_eq!(store.messages(second).unwrap()[1].content, "22");
        assert_eq!(store.messages(first).unwrap()[1].content, "1");
        assert_eq!(
            app.open_chats.len(),
            1,
            "only the open chat stays in memory"
        );
    }

    #[test]
    fn deleting_the_chat_that_gets_a_reply_is_safe() {
        let (mut app, store) = app();
        let id = send(&mut app, "Hello");
        event(&mut app, Event::Text("Hi".into()));
        let _ = app.update(Message::Delete {
            item: Item::Chat(id),
            with_chats: true,
        });
        event(&mut app, Event::Text("!".into()));
        assert!(app.job.is_none() && app.chats.is_empty());
        assert_eq!(app.page, Page::New);
        assert!(store.load().chats.is_empty());
    }

    #[test]
    fn nothing_is_lost_when_ollama_is_away() {
        let (mut app, _) = app();
        let _ = app.update(Message::ModelsFound(Err(Failure::not_running())));
        app.input = text_editor::Content::with_text("Hello");
        let _ = app.update(Message::Send);
        assert_eq!(
            app.notice.as_ref().unwrap().failure.problem,
            Problem::NotRunning
        );
        assert!(app.chats.is_empty() && app.input.text().contains("Hello"));
        let _ = app.update(Message::ModelsFound(Ok(vec![])));
        assert!(app.notice.is_none());
        let _ = app.update(Message::Send);
        assert!(
            app.notice
                .as_ref()
                .unwrap()
                .failure
                .help
                .contains("Models page")
        );
    }

    #[cfg(unix)]
    #[test]
    fn ollama_is_started_once_and_only_when_needed() {
        let (mut app, _) = app();
        assert!(app.server.is_none(), "it was already running");
        let not_running = || Message::ModelsFound(Err(Failure::not_running()));

        // Not installed: say how to install it, and keep looking.
        app.find_ollama = || None;
        app.may_start = true;
        let _ = app.update(not_running());
        let failure = &app.notice.as_ref().unwrap().failure;
        assert_eq!(failure.problem, Problem::NotInstalled);
        assert!(failure.help.contains("install it for you"));
        let _ = app.update(not_running());
        let failure = &app.notice.as_ref().unwrap().failure;
        assert_eq!(failure.problem, Problem::NotInstalled, "it stays there");

        // Installed: "Try again" starts it.
        app.find_ollama = || Some(server::tests::fake("exec sleep 60").0);
        let _ = app.update(Message::Retry);
        let _ = app.update(not_running());
        assert!(app.is_starting() && app.server.is_some() && app.notice.is_none());
        let _ = app.update(not_running());
        assert!(app.is_starting(), "it gets time to start");

        let _ = app.update(Message::ModelsFound(Ok(vec![])));
        assert!(!app.is_starting() && app.server.as_ref().unwrap().ready);
        // When it goes away later, the user decides.
        let _ = app.update(not_running());
        assert_eq!(
            app.notice.as_ref().unwrap().failure.problem,
            Problem::NotRunning
        );
    }

    #[test]
    fn models_are_installed_cancelled_and_deleted() {
        let (mut app, _) = app();
        let _ = app.update(Message::ShowModels(Shelf::Code));
        assert_eq!((app.page, app.shelf), (Page::Models, Shelf::Code));
        assert!(app.ram.is_some());

        let tag = "qwen2.5-coder:1.5b-instruct-q4_K_M".to_owned();
        let _ = app.update(Message::Install(tag.clone()));
        let _ = app.update(Message::Install(tag.clone()));
        assert_eq!(app.downloads.len(), 1, "a second click changes nothing");
        assert_eq!(app.downloads[0].total, 986_000_000);
        let number = app.downloads[0].number;
        let step = |done| PullEvent::Progress {
            step: "Downloading".into(),
            done,
            total: 986_000_000,
        };
        let pull = |event| Message::Pull { number, event };
        let _ = app.update(pull(step(493_000_000)));
        assert_eq!(app.download(&tag).unwrap().percent(), "50%");

        // Closing the app asks first.
        let _ = app.update(Message::CloseWindow(window::Id::unique()));
        assert!(matches!(app.dialog, Some(Dialog::Quit)) && app.downloads.len() == 1);
        let _ = app.update(Message::CloseDialog);

        // A failure can be tried again, and cancelling ignores late events.
        let _ = app.update(pull(PullEvent::Failed(Failure::other("Oops", ""))));
        assert!(app.downloads.is_empty());
        let _ = app.update(Message::Retry);
        assert!(app.notice.is_none());
        let number = app.downloads[0].number;
        let _ = app.update(Message::CancelDownload(number));
        let _ = app.update(Message::Pull {
            number,
            event: step(1),
        });
        assert!(app.downloads.is_empty());

        let model = app.models()[0].clone();
        let _ = app.update(Message::AskDeleteModel(model.clone()));
        let _ = app.update(Message::DeleteModel(model.name));
        assert!(app.dialog.is_none());
        // The picked model is gone, so another one is picked.
        let _ = app.update(Message::ModelsFound(Ok(vec![app.models()[0].clone()])));
        assert_eq!(app.model().unwrap().name, app.models()[0].name);
    }

    #[test]
    fn the_layout_is_remembered() {
        let (mut app, store) = app();
        let _ = app.update(Message::OpenSettings);
        let _ = app.update(Message::SettingsWidth(Width::Wide));
        let _ = app.update(Message::ToggleSidebar);
        let _ = app.update(Message::SaveSettings);
        let saved = store.load().settings;
        assert!(saved.sidebar_hidden, "saving the dialog must not undo it");
        assert_eq!(saved.width, Width::Wide);
        assert!(saved.model.is_some());
    }

    #[test]
    fn ollama_is_installed_from_the_app() {
        let (mut app, _) = app();
        app.find_ollama = || None;
        let _ = app.update(Message::ModelsFound(Err(Failure::not_running())));
        assert!(app.notice.is_some());
        // The installer itself doesn't run, because nobody polls the task.
        let _ = app.update(Message::InstallOllama);
        assert!(app.notice.is_none());
        let step = setup::Event::Progress(Some("Downloading Ollama".into()), Some(0.5));
        let _ = app.update(Message::Setup(step));
        let _ = app.update(Message::ModelsFound(Err(Failure::not_running())));
        assert!(app.notice.is_none(), "it is on its way");
        assert_eq!(app.setup.as_ref().unwrap().progress, Some(0.5));
        let _ = app.update(Message::Setup(setup::Event::Done));
        let _ = app.update(Message::SetupSettled);
        assert!(app.setup.is_none() && app.may_start);

        let _ = app.update(Message::InstallOllama);
        let failed = setup::Event::Failed(Failure::not_installed());
        let _ = app.update(Message::Setup(failed));
        assert!(app.setup.is_none() && app.notice.is_some());
    }

    #[test]
    fn hardware_can_be_typed_in() {
        let (mut app, store) = app();
        app.ram = None;
        assert_eq!(app.room(), None);
        let _ = app.update(Message::EditHardware);
        let _ = app.update(Message::HardwareRam(" 16 GB".into()));
        let _ = app.update(Message::HardwareVram("7,5".into()));
        let _ = app.update(Message::SaveHardware);
        let room = app.room().unwrap();
        assert_eq!((room.ram, room.vram), (16_000_000_000, 7_500_000_000));
        assert!(app.client.vram > 6_000_000_000);
        assert_eq!(store.load().settings.hardware.ram_gb, Some(16.0));
        // Empty boxes bring back what was found.
        let _ = app.update(Message::EditHardware);
        let _ = app.update(Message::HardwareRam(String::new()));
        let _ = app.update(Message::HardwareVram("lots".into()));
        let _ = app.update(Message::SaveHardware);
        assert_eq!(app.settings.hardware, Correction::default());
    }
}
