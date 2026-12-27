//! The state of the app and everything that can change it.

use crate::{
    buddy::{
        helper::{self, Facts, Helper, Hint},
        mood::Mood,
        voice::Volume,
        worker::Worker,
    },
    catalog::Shelf,
    chat::{Conversation, INPUT, Job, MESSAGES, Models, Notice, Pending, Phase, Retry},
    downloads::Download,
    files::{self, Attachment, Contents},
    guide::Guide,
    look::{self, Background, Look},
    ollama::{self, Abilities, Client, Event, Failure, Model, PullEvent},
    prompt::{Mode, Tone, shorten},
    server::{self, Server},
    setup::{self, Setup},
    store::{self, Chat, Creativity, Id, Project, Settings, Store, Width},
    system::{self, Computer, Correction, Ram, Room},
};
use iced::{
    Size, Subscription, Task, keyboard,
    keyboard::key::Named,
    widget::{Id as WidgetId, operation, scrollable, text_editor},
    window,
};
use std::{collections::HashMap, io, path::PathBuf, time::Duration};

/// The text box for renaming, so that it can be focused.
pub const RENAME: WidgetId = WidgetId::new("rename");
pub const SETTINGS_NAME: WidgetId = WidgetId::new("settings-name");
pub const SEARCH: WidgetId = WidgetId::new("search");

/// What the main area shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// A new chat that has no messages yet.
    New,
    Chat(Id),
    Project(Id),
    /// Installing and deleting models.
    Models,
    /// How everything works.
    Guide,
}

/// Something in the sidebar that can be renamed or deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Chat(Id),
    Project(Id),
}

/// What a new chat will start with.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub project: Option<Id>,
    pub mode: Mode,
    pub tone: Tone,
}

#[derive(Debug, Clone)]
pub enum Dialog {
    Delete(Item),
    DeleteModel(Model),
    /// A model is still downloading while the user closes the app.
    Quit,
    Settings(Box<EditSettings>),
    /// Picking a symbol for a project.
    Symbol(Id),
}

/// The settings while they are changed.
#[derive(Debug, Clone)]
pub struct EditSettings {
    pub settings: Settings,
    /// The tone being written, before it is added.
    pub new_tone: String,
    pub tab: Tab,
}

/// A part of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    You,
    Look,
    Pista,
    Answers,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::You, Tab::Look, Tab::Pista, Tab::Answers];
}

/// What a picture is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureFor {
    Photo,
    Background,
    Project(Id),
}

/// What the background was painted for: the look and the size in pixels.
type Painted = (Look, u32, u32);

#[derive(Debug, Clone)]
pub enum Message {
    ToggleSidebar,
    NewChat,
    Open(Page),
    LeaveProject,
    ToggleProject(Id),
    NewProject,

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
    Pin(Id),
    Duplicate(Id),
    Export(Id),
    Exported(Result<(), String>),
    Search(String),
    SearchFound {
        search: String,
        chats: Vec<Id>,
    },
    FocusSearch,

    Instructions(text_editor::Action),
    RemoveProjectFile(Attachment),
    /// Opens the system's window for picking files, for the message or for a project.
    PickFiles(Option<Id>),
    FilesPicked {
        project: Option<Id>,
        paths: Vec<PathBuf>,
    },
    FileRead {
        name: String,
        project: Option<Id>,
        result: Result<Contents, String>,
    },
    /// Files are held over the window, or not any more.
    Hovering(bool),
    RemovePending(usize),
    RemoveKept(usize),

    OpenSettings,
    OpenSettingsAt(Tab),
    SettingsTab(Tab),
    SettingsAbout(text_editor::Action),
    SettingsLook(Look),
    /// `None` switches it off.
    SettingsWorker(Option<Worker>),
    SettingsHelper(bool),
    SettingsVolume(Volume),
    PickPicture(PictureFor),
    /// `None` when the window was closed without picking one.
    PicturePicked(PictureFor, Option<Result<Vec<u8>, String>>),
    AskSymbol(Id),
    PickSymbol(Id, &'static str),
    /// The background is ready.
    PaintedBackground(Box<Painted>, Option<iced::widget::image::Handle>),
    WindowSize(window::Id, Size),
    WindowScale(f32),
    WindowFocus(bool),
    Helper(helper::Event),
    /// The pista above the input has danced enough.
    CheerOver,
    SettingsName(String),
    SettingsMode(Mode),
    SettingsTone(Tone),
    SettingsNewTone(String),
    SettingsAddTone,
    SettingsRemoveTone(Tone),
    SettingsTimeout(Minutes),
    SettingsWidth(Width),
    SettingsContext(Context),
    SettingsCreativity(Creativity),
    SaveSettings,
    CloseDialog,

    Input(text_editor::Action),
    Send,
    Stop,
    Again,
    Edit(usize),
    StopEditing,
    /// Puts an example into the input.
    UseIdea(&'static str),
    ToggleThink,
    ToggleThoughts(usize),
    AbilitiesFound(HashMap<String, Abilities>),
    GuideSection(usize),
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

/// A choice in the settings for how much a model keeps in mind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context(pub Option<u32>);

impl Context {
    pub const ALL: [Context; 6] = [
        Context(None),
        Context(Some(4096)),
        Context(Some(8192)),
        Context(Some(16384)),
        Context(Some(32768)),
        Context(Some(65536)),
    ];
}

impl std::fmt::Display for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str("Automatic"),
            // A page has about 500 words, and a word about 1.4 tokens.
            Some(tokens) => write!(f, "{tokens} tokens, about {} pages", tokens / 700),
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
    pub(crate) projects: Vec<Project>,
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

    /// Files for the message that is being written.
    pub(crate) pending: Vec<Pending>,
    /// How many files are being read right now.
    pub(crate) reading: usize,
    /// The message that is being changed, and its files that stay.
    pub(crate) editing: Option<usize>,
    pub(crate) kept: Vec<Attachment>,
    pub(crate) hovering: bool,
    /// Small versions of the pictures in the open chats, by the name of their file.
    pub(crate) thumbnails: HashMap<String, iced::widget::image::Handle>,
    /// What the models can do, by their name.
    pub(crate) abilities: HashMap<String, Abilities>,
    /// The reply whose thoughts are shown.
    pub(crate) thoughts: Option<usize>,
    pub(crate) search: String,
    /// Chats that have the searched words in their messages.
    pub(crate) found: Vec<Id>,
    /// The instructions of the project on screen.
    pub(crate) instructions: text_editor::Content,
    pub(crate) guide: Guide,

    pub(crate) helper: Helper,
    /// How the last answer ended, and in which chat. It is shown for a moment.
    pub(crate) cheer: Option<(Id, Mood)>,
    /// The text about the user, while the settings are open.
    pub(crate) about: text_editor::Content,
    /// The pictures of the look, by the name of their file.
    pub(crate) pictures: HashMap<String, iced::widget::image::Handle>,
    pub(crate) background: Option<iced::widget::image::Handle>,
    painted: Option<Painted>,
    painting: bool,
    pub(crate) window: Size,
    scale: f32,
}

impl App {
    pub fn start() -> (Self, Task<Message>) {
        let (mut app, task) = Self::with(Store::new(Store::default_dir()), ollama::DEFAULT_URL);
        app.may_start = true;
        app.helper.may_talk = true;
        let hello = app.greet();
        (app, Task::batch([task, hello]))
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
            pending: Vec::new(),
            reading: 0,
            editing: None,
            kept: Vec::new(),
            hovering: false,
            thumbnails: HashMap::new(),
            abilities: HashMap::new(),
            thoughts: None,
            search: String::new(),
            found: Vec::new(),
            instructions: text_editor::Content::new(),
            guide: Guide::default(),
            helper: Helper::default(),
            cheer: None,
            about: text_editor::Content::new(),
            pictures: HashMap::new(),
            background: None,
            painted: None,
            painting: false,
            window: Size::ZERO,
            scale: 1.0,
            store,
            settings: loaded.settings,
            projects: loaded.projects,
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
            app.show_look(),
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
        let keys = iced::event::listen_with(|event, _, id| match event {
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                match key.as_ref() {
                    keyboard::Key::Named(Named::Escape) => Some(Message::Escape),
                    keyboard::Key::Named(Named::F1) => Some(Message::Open(Page::Guide)),
                    keyboard::Key::Character("k") if modifiers.command() => {
                        Some(Message::FocusSearch)
                    }
                    keyboard::Key::Character("o") if modifiers.command() => {
                        Some(Message::PickFiles(None))
                    }
                    keyboard::Key::Character(",") if modifiers.command() => {
                        Some(Message::OpenSettings)
                    }
                    keyboard::Key::Character("n") if modifiers.command() => Some(Message::NewChat),
                    keyboard::Key::Character("b") if modifiers.command() => {
                        Some(Message::ToggleSidebar)
                    }
                    _ => None,
                }
            }
            iced::Event::Window(event) => match event {
                window::Event::Opened { size, .. } | window::Event::Resized(size) => {
                    Some(Message::WindowSize(id, size))
                }
                window::Event::Rescaled(scale) => Some(Message::WindowScale(scale)),
                window::Event::Focused => Some(Message::WindowFocus(true)),
                window::Event::Unfocused => Some(Message::WindowFocus(false)),
                window::Event::FileHovered(_) => Some(Message::Hovering(true)),
                window::Event::FilesHoveredLeft => Some(Message::Hovering(false)),
                window::Event::FileDropped(path) => Some(Message::FilesPicked {
                    project: None,
                    paths: vec![path],
                }),
                _ => None,
            },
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
        if self.settings.helper {
            let tick = iced::time::every(Duration::from_secs(10));
            all.push(tick.map(|_| Message::Helper(helper::Event::Tick)));
        }
        if self.cheer.is_some() {
            all.push(iced::time::every(Duration::from_secs(4)).map(|_| Message::CheerOver));
        }
        if self.page == Page::Models {
            all.push(iced::time::every(Duration::from_secs(3)).map(|_| Message::Tick));
        }
        Subscription::batch(all)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let before = Facts::of(self);
        let task = self.change(message);
        let news = self.comment(&before);
        Task::batch([task, news, self.show_look()])
    }

    fn change(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleSidebar => {
                self.settings.sidebar_hidden = !self.settings.sidebar_hidden;
                self.save_settings();
            }
            Message::NewChat => {
                let project = self.current_project();
                let task = self.open(Page::New);
                self.draft.project = project;
                return task;
            }
            Message::Open(page) => return self.open(page),
            Message::LeaveProject => self.draft.project = None,
            Message::ToggleProject(id) => {
                if let Some(project) = self.projects.iter_mut().find(|g| g.id == id) {
                    project.expanded = !project.expanded;
                }
                self.save_projects();
            }
            Message::NewProject => {
                let id = store::new_id();
                self.projects.push(Project {
                    id,
                    name: "New project".to_owned(),
                    expanded: true,
                    ..Project::default()
                });
                self.save_projects();
                return Task::batch([self.open(Page::Project(id)), self.rename(Item::Project(id))]);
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
                self.change_chat(chat, |c| c.project = to);
                if let Some(project) = self.projects.iter_mut().find(|g| Some(g.id) == to) {
                    project.expanded = true;
                    self.save_projects();
                }
            }

            Message::Pin(id) => {
                self.menu = None;
                self.change_chat(id, |c| c.pinned = !c.pinned);
            }
            Message::Duplicate(id) => {
                self.menu = None;
                return self.duplicate(id);
            }
            Message::Export(id) => {
                self.menu = None;
                return self.export(id);
            }
            Message::Exported(result) => {
                if let Err(e) = result {
                    self.notice = Some(Failure::other("The chat could not be saved", e).into());
                }
            }
            Message::FocusSearch => {
                if self.settings.sidebar_hidden {
                    self.settings.sidebar_hidden = false;
                    self.save_settings();
                }
                return Task::batch([operation::focus(SEARCH), operation::select_all(SEARCH)]);
            }
            Message::Search(search) => {
                self.search = search;
                self.found.clear();
                let search = self.search.trim().to_owned();
                if search.chars().count() < 2 {
                    return Task::none();
                }
                let store = self.store.clone();
                let ids: Vec<_> = self.chats.iter().map(|c| c.id).collect();
                let look = async move {
                    let words = search.clone();
                    let work = tokio::task::spawn_blocking(move || store.search(&ids, &words));
                    (search, work.await.unwrap_or_default())
                };
                return Task::perform(look, |(search, chats)| Message::SearchFound {
                    search,
                    chats,
                });
            }
            Message::SearchFound { search, chats } => {
                if self.search.trim() == search {
                    self.found = chats;
                }
            }

            Message::Instructions(action) => {
                let changed = action.is_edit();
                self.instructions.perform(action);
                if changed && let Page::Project(id) = self.page {
                    let text = self.instructions.text().trim_end().to_owned();
                    if let Some(project) = self.projects.iter_mut().find(|p| p.id == id) {
                        project.instructions = text;
                    }
                    self.save_projects();
                }
            }
            Message::RemoveProjectFile(file) => {
                for project in &mut self.projects {
                    project.files.retain(|f| *f != file);
                }
                self.save_projects();
                self.store.delete_files(&[file]);
            }
            Message::PickFiles(project) => {
                if self.dialog.is_some() || matches!(self.page, Page::Models | Page::Guide) {
                    return Task::none();
                }
                let pick = async move {
                    let mut window = rfd::AsyncFileDialog::new().set_title("Add files");
                    let documents = files::DOCUMENTS.to_vec();
                    if project.is_none() {
                        let all = [&files::PICTURES[..], &documents].concat();
                        window = window
                            .add_filter("Documents and pictures", &all)
                            .add_filter("Pictures", &files::PICTURES);
                    }
                    window = window
                        .add_filter("Documents", &documents)
                        .add_filter("All files", &["*"]);
                    let picked = window.pick_files().await.unwrap_or_default();
                    picked.iter().map(|f| f.path().to_owned()).collect()
                };
                return Task::perform(pick, move |paths| Message::FilesPicked { project, paths });
            }
            Message::FilesPicked { project, paths } => {
                self.hovering = false;
                if project.is_none() && matches!(self.page, Page::Models | Page::Guide) {
                    return Task::none();
                }
                return Task::batch([self.add_files(paths, project), operation::focus(INPUT)]);
            }
            Message::FileRead {
                name,
                project,
                result,
            } => self.file_read(name, project, result),
            Message::Hovering(hovering) => self.hovering = hovering,
            Message::RemovePending(index) => {
                if index < self.pending.len() {
                    self.pending.remove(index);
                }
            }
            Message::RemoveKept(index) => {
                if index < self.kept.len() {
                    self.kept.remove(index);
                }
            }

            Message::OpenSettings => return self.change(Message::OpenSettingsAt(Tab::You)),
            Message::OpenSettingsAt(tab) => {
                self.about = text_editor::Content::with_text(&self.settings.about);
                self.dialog = Some(Dialog::Settings(Box::new(EditSettings {
                    settings: self.settings.clone(),
                    new_tone: String::new(),
                    tab,
                })));
                if tab == Tab::You {
                    return operation::focus(SETTINGS_NAME);
                }
            }
            Message::SettingsTab(tab) => {
                if let Some(Dialog::Settings(edit)) = &mut self.dialog {
                    edit.tab = tab;
                }
                if tab == Tab::You {
                    return operation::focus(SETTINGS_NAME);
                }
            }
            Message::SettingsAbout(action) => self.about.perform(action),
            Message::SettingsLook(look) => self.edit_settings(|s| s.look = look),
            Message::SettingsWorker(figure) => self.edit_settings(|s| {
                s.worker = figure.is_some();
                s.figure = figure.unwrap_or(s.figure);
            }),
            Message::SettingsHelper(on) => {
                self.edit_settings(|s| s.helper = on);
                if on {
                    return self.say(Hint::new("hello"));
                }
                self.hush();
            }
            Message::SettingsVolume(volume) => {
                self.edit_settings(|s| s.volume = volume);
                return self.try_voice();
            }
            Message::PickPicture(what) => return pick_picture(what),
            Message::PicturePicked(what, picked) => match picked {
                Some(Ok(bytes)) => self.use_picture(what, &bytes),
                Some(Err(e)) => {
                    self.dialog = None;
                    self.notice = Some(Failure::other("The picture can't be used", e).into());
                }
                None => {}
            },
            Message::AskSymbol(id) => {
                self.menu = None;
                self.dialog = Some(Dialog::Symbol(id));
            }
            Message::PickSymbol(id, symbol) => {
                self.dialog = None;
                if let Some(project) = self.projects.iter_mut().find(|p| p.id == id) {
                    project.symbol = Some(symbol.to_owned());
                    project.picture = None;
                }
                self.save_projects();
                self.clean_look();
            }
            Message::PaintedBackground(painted, picture) => {
                self.painting = false;
                self.background = picture;
                self.painted = Some(*painted);
            }
            Message::WindowSize(id, size) => {
                let first = self.window == Size::ZERO;
                self.window = size;
                if first {
                    return window::scale_factor(id).map(Message::WindowScale);
                }
            }
            Message::WindowScale(scale) => self.scale = scale,
            Message::WindowFocus(focused) => self.helper.focused = focused,
            Message::Helper(event) => return self.helper_event(event),
            Message::CheerOver => self.cheer = None,
            Message::SettingsName(name) => self.edit_settings(|s| s.name = name),
            Message::SettingsMode(mode) => self.edit_settings(|s| s.mode = mode),
            Message::SettingsTone(tone) => self.edit_settings(|s| s.tone = tone),
            Message::SettingsWidth(width) => self.edit_settings(|s| s.width = width),
            Message::SettingsContext(Context(tokens)) => {
                self.edit_settings(|s| s.context = tokens);
            }
            Message::SettingsCreativity(creativity) => {
                self.edit_settings(|s| s.creativity = creativity);
            }
            Message::SettingsTimeout(Minutes(n)) => {
                self.edit_settings(|s| s.timeout_minutes = n);
            }
            Message::SettingsNewTone(text) => {
                if let Some(Dialog::Settings(edit)) = &mut self.dialog {
                    edit.new_tone = text;
                }
            }
            Message::SettingsAddTone => {
                if let Some(Dialog::Settings(edit)) = &mut self.dialog {
                    add_tone(&mut edit.settings, &std::mem::take(&mut edit.new_tone));
                }
            }
            Message::SettingsRemoveTone(tone) => self.edit_settings(|s| {
                s.custom_tones.retain(|t| *t != tone);
                if s.tone == tone {
                    s.tone = Tone::default();
                }
            }),
            Message::SaveSettings => {
                if let Some(Dialog::Settings(edit)) = self.dialog.take() {
                    let mut settings = edit.settings;
                    add_tone(&mut settings, &edit.new_tone);
                    settings.name = settings.name.trim().to_owned();
                    settings.about = self.about.text().trim().to_owned();
                    self.draft.mode = settings.mode;
                    self.draft.tone = settings.tone.clone();
                    // These may have been changed while the dialog was open.
                    settings.model = self.settings.model.take();
                    settings.sidebar_hidden = self.settings.sidebar_hidden;
                    settings.hardware = self.settings.hardware;
                    settings.think = self.settings.think;
                    // The window stays as big as it is, so bigger things have less room.
                    self.window = self.window * (self.zoom() / settings.look.zoom());
                    self.settings = settings;
                    self.set_up_client();
                    self.save_settings();
                    self.clean_look();
                    return operation::focus(INPUT);
                }
            }
            Message::CloseDialog => {
                if matches!(self.dialog.take(), Some(Dialog::Settings(_))) {
                    // Pictures that were picked but not saved.
                    self.clean_look();
                }
                return operation::focus(INPUT);
            }

            Message::Input(action) => self.input.perform(action),
            Message::Send => return self.send(),
            Message::Stop => self.stop(),
            Message::Again => return self.again(),
            Message::Edit(index) => return self.edit(index),
            Message::StopEditing => self.stop_editing(),
            Message::UseIdea(text) => {
                self.input = text_editor::Content::with_text(text);
                self.input
                    .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
                return operation::focus(INPUT);
            }
            Message::ToggleThink => {
                self.settings.think = !self.settings.think;
                self.save_settings();
            }
            Message::ToggleThoughts(index) => {
                self.thoughts = (self.thoughts != Some(index)).then_some(index);
            }
            Message::AbilitiesFound(all) => self.abilities.extend(all),
            Message::GuideSection(index) => self.guide.open(index),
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
                return self.change(Message::OpenSettingsAt(Tab::Answers));
            }
            Message::FindModels => return self.find_models(),
            Message::ModelsFound(result) => {
                self.models_found(result);
                return self.find_abilities();
            }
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
                    return self.change(Message::CloseDialog);
                } else if self.editing.is_some() {
                    self.stop_editing();
                } else if !self.search.is_empty() {
                    self.search.clear();
                    self.found.clear();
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

    /// Opens a page. Files for a message in another chat that was not sent are forgotten.
    pub(crate) fn open(&mut self, page: Page) -> Task<Message> {
        let aside = |page| matches!(page, Page::Models | Page::Guide);
        if page != self.page {
            self.stop_editing();
            // A look at the models or the guide in between is fine.
            if !aside(page) && !aside(self.page) {
                self.pending.clear();
            }
        }
        self.show(page)
    }

    /// Opens a page and keeps the message that is being written, with its files.
    pub(crate) fn show(&mut self, page: Page) -> Task<Message> {
        self.finish_rename();
        self.menu = None;
        if let Page::Chat(id) = page
            && !self.read_chat(id)
        {
            return Task::none();
        }
        self.draft = Draft {
            project: match page {
                Page::Project(id) => Some(id),
                _ => None,
            },
            mode: self.settings.mode,
            tone: self.settings.tone.clone(),
        };
        self.page = page;
        self.shown = SHOWN;
        self.thoughts = None;
        if page == Page::Guide {
            self.guide.load();
        }
        if let Page::Project(id) = page {
            let text = self.project(id).map_or("", |p| &p.instructions);
            self.instructions = text_editor::Content::with_text(text);
        }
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

    /// The project that is on screen, or that the open chat is in.
    fn current_project(&self) -> Option<Id> {
        match self.page {
            Page::New => self.draft.project,
            Page::Chat(id) => self.chat(id)?.project,
            Page::Project(id) => Some(id),
            Page::Models | Page::Guide => None,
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
            Item::Project(id) => {
                if let Some(project) = self.projects.iter_mut().find(|g| g.id == id) {
                    project.name = name;
                }
                self.save_projects();
            }
        }
    }

    fn delete(&mut self, item: Item, with_chats: bool) -> Task<Message> {
        self.dialog = None;
        self.renaming = None;
        let (project, chats): (_, Vec<Id>) = match item {
            Item::Chat(id) => (None, vec![id]),
            Item::Project(id) => (Some(id), self.chats_in(Some(id)).map(|c| c.id).collect()),
        };
        for id in chats {
            if project.is_some() && !with_chats {
                self.change_chat(id, |c| c.project = None);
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
        if let Some(id) = project {
            for project in self.projects.iter().filter(|g| g.id == id) {
                self.store.delete_files(&project.files);
            }
            self.projects.retain(|g| g.id != id);
            self.save_projects();
            self.clean_look();
        }
        let gone = match self.page {
            Page::New => self.draft.project.is_some() && self.draft.project == project,
            Page::Chat(id) => self.chat(id).is_none(),
            Page::Project(id) => Some(id) == project,
            Page::Models | Page::Guide => false,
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

    pub(crate) fn edit_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        if let Some(Dialog::Settings(edit)) = &mut self.dialog {
            change(&mut edit.settings);
        }
    }

    pub(crate) fn save_settings(&mut self) {
        let result = self.store.save_settings(&self.settings);
        self.report("save the settings", result);
    }

    /// Whether the window is too small for everything next to each other.
    pub(crate) fn is_narrow(&self) -> bool {
        self.window.width < 900.0
    }

    /// The size of everything in the window, for screens that are hard to read.
    pub fn zoom(&self) -> f32 {
        self.settings.look.zoom()
    }

    /// Uses the colours of the look, and paints the background again if it changed.
    fn show_look(&mut self) -> Task<Message> {
        let look = self.shown_settings().look.clone();
        crate::theme::set(look.colors());
        let mut wanted: Vec<String> = look.photo.iter().cloned().collect();
        wanted.extend(self.projects.iter().filter_map(|p| p.picture.clone()));
        for file in wanted {
            if self.pictures.contains_key(&file) {
                continue;
            }
            // Photos are round, and symbols only have round corners.
            let radius = if look.photo.as_ref() == Some(&file) {
                0.5
            } else {
                0.24
            };
            let bytes = self.store.read_look(&file).ok();
            if let Some(picture) = bytes.and_then(|b| look::rounded(&b, radius)) {
                self.pictures.insert(file, picture);
            }
        }

        if self.window == Size::ZERO || self.painting {
            return Task::none();
        }
        let pixels = |length: f32| (length * self.scale * self.zoom()).round() as u32;
        let (width, height) = (pixels(self.window.width), pixels(self.window.height));
        // Only what can be seen in the background counts.
        let mut key = Look {
            photo: None,
            size: 100,
            ..look
        };
        if key.background != Background::Own {
            key.picture = None;
            key.cover = 0;
        }
        let painted = (key, width, height);
        if self.painted.as_ref() == Some(&painted) {
            return Task::none();
        }
        if painted.0.background == Background::Plain {
            self.background = None;
            self.painted = Some(painted);
            return Task::none();
        }
        self.painting = true;
        let store = self.store.clone();
        let work = tokio::task::spawn_blocking(move || {
            let (look, width, height) = &painted;
            let own = look.picture.as_ref().and_then(|p| store.read_look(p).ok());
            let picture = look::paint(look, own.as_deref(), *width, *height);
            (painted, picture)
        });
        Task::perform(work, |done| match done {
            Ok((painted, picture)) => Message::PaintedBackground(Box::new(painted), picture),
            // The work was stopped, because the app closes.
            Err(_) => Message::CloseMenu,
        })
    }

    /// Lets the user hear how loud the pista is now.
    fn try_voice(&mut self) -> Task<Message> {
        if self.shown_settings().volume == Volume::Off {
            self.hush();
            return Task::none();
        }
        self.say_aloud("voice_on")
    }

    fn use_picture(&mut self, what: PictureFor, bytes: &[u8]) {
        let ending = if what == PictureFor::Background {
            "jpg"
        } else {
            "png"
        };
        let file = match self.store.add_look(bytes, ending) {
            Ok(file) => file,
            Err(e) => {
                self.report("save the picture", Err(e));
                return;
            }
        };
        match what {
            PictureFor::Photo => self.edit_settings(|s| s.look.photo = Some(file)),
            PictureFor::Background => self.edit_settings(|s| {
                s.look.picture = Some(file);
                s.look.background = Background::Own;
            }),
            PictureFor::Project(id) => {
                self.dialog = None;
                if let Some(project) = self.projects.iter_mut().find(|p| p.id == id) {
                    project.picture = Some(file);
                }
                self.save_projects();
                self.clean_look();
            }
        }
    }

    /// Deletes pictures that are not used any more.
    fn clean_look(&mut self) {
        let look = &self.settings.look;
        let of_projects = self.projects.iter().filter_map(|p| p.picture.as_deref());
        let used: Vec<&str> = look
            .photo
            .as_deref()
            .into_iter()
            .chain(look.picture.as_deref())
            .chain(of_projects)
            .collect();
        self.store.clean_look(&used);
        self.pictures
            .retain(|file, _| used.contains(&file.as_str()));
    }

    pub(crate) fn save_projects(&mut self) {
        let result = self.store.save_projects(&self.projects);
        self.report("save the projects", result);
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
        let room = self.room();
        self.client.vram = room.map_or(0, Room::usable_vram);
        self.client.context = self
            .settings
            .context
            .unwrap_or_else(|| room.map_or(4096, Room::context));
        self.client.temperature = self.settings.creativity.temperature();
    }

    /// The round photo of the user, if there is one.
    pub(crate) fn photo(&self) -> Option<&iced::widget::image::Handle> {
        self.pictures
            .get(self.shown_settings().look.photo.as_ref()?)
    }

    pub(crate) fn chat(&self, id: Id) -> Option<&Chat> {
        self.chats.iter().find(|c| c.id == id)
    }

    pub(crate) fn project(&self, id: Id) -> Option<&Project> {
        self.projects.iter().find(|g| g.id == id)
    }

    pub(crate) fn chats_in(&self, project: Option<Id>) -> impl Iterator<Item = &Chat> {
        self.chats.iter().filter(move |c| c.project == project)
    }

    pub(crate) fn name(&self, item: Item) -> Option<&str> {
        match item {
            Item::Chat(id) => self.chat(id).map(|c| c.title.as_str()),
            Item::Project(id) => self.project(id).map(|g| g.name.as_str()),
        }
    }
}

/// Opens the system's window for picking a picture and makes it small enough.
fn pick_picture(what: PictureFor) -> Task<Message> {
    let pick = async move {
        let window = rfd::AsyncFileDialog::new()
            .set_title("Pick a picture")
            .add_filter("Pictures", &files::PICTURES);
        let path = window.pick_file().await?.path().to_owned();
        let work = tokio::task::spawn_blocking(move || {
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            match what {
                PictureFor::Photo => look::square(&bytes, 256),
                PictureFor::Project(_) => look::square(&bytes, 128),
                PictureFor::Background => look::shrink(&bytes, 2880),
            }
        });
        Some(work.await.unwrap_or_else(|e| Err(e.to_string())))
    };
    Task::perform(pick, move |picked| Message::PicturePicked(what, picked))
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
        app.ram = None;
        app.set_up_client();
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

    fn new_project(app: &mut App, name: &str) -> Id {
        let _ = app.update(Message::NewProject);
        let _ = app.update(Message::RenameInput(name.into()));
        let _ = app.update(Message::RenameDone);
        app.projects.last().unwrap().id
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
    fn chats_stay_in_their_project_until_moved() {
        let (mut app, store) = app();
        let study = new_project(&mut app, "Study");
        let _ = app.update(Message::Open(Page::Project(study)));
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
            item: Item::Project(study),
            with_chats: false,
        };
        let _ = app.update(delete);
        let loaded = store.load();
        assert!(loaded.projects.is_empty());
        assert_eq!(loaded.chats.len(), 2);
        assert_eq!(
            store.messages(second).unwrap().len(),
            2,
            "moving keeps the messages"
        );

        let work = new_project(&mut app, "Work");
        let _ = app.update(Message::Move {
            chat: first,
            to: Some(work),
        });
        let _ = app.update(Message::Delete {
            item: Item::Project(work),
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
        let request = app.request(id).unwrap().0;
        assert_eq!(request.len(), 3);
        for part in ["Sara", "patient tutor", "like a pirate"] {
            assert!(request[0].content.contains(part), "{part} is missing");
        }
        let _ = app.update(Message::PickMode(Mode::Code));
        assert!(
            app.request(id).unwrap().0[0]
                .content
                .contains("programming")
        );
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
            app.request(id).unwrap().0.len(),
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

    fn file(app: &mut App, project: Option<Id>, name: &str, kind: files::Kind, data: &[u8]) {
        app.reading += 1;
        let contents = Contents {
            kind,
            data: data.to_vec(),
            tokens: files::tokens(&String::from_utf8_lossy(data)),
        };
        let _ = app.update(Message::FileRead {
            name: name.into(),
            project,
            result: Ok(contents),
        });
    }

    #[test]
    fn documents_are_sent_with_the_message() {
        let (mut app, store) = app();
        let study = new_project(&mut app, "Study");
        let _ = app.update(Message::Open(Page::Project(study)));
        let action = text_editor::Edit::Paste(std::sync::Arc::new("Use British spelling.".into()));
        let _ = app.update(Message::Instructions(text_editor::Action::Edit(action)));
        let document = files::Kind::Document;
        file(
            &mut app,
            Some(study),
            "notes.txt",
            document,
            b"The exam is on Friday.",
        );
        assert_eq!(store.load().projects[0].files.len(), 1);

        file(
            &mut app,
            None,
            "bridge.pdf",
            document,
            b"The bridge is red.",
        );
        assert_eq!((app.pending.len(), app.reading), (1, 0));
        // A file alone is enough for a message.
        let id = send(&mut app, "");
        assert!(app.pending.is_empty());
        let (request, note) = app.request(id).unwrap();
        for part in ["British spelling", "exam is on Friday", "bridge is red"] {
            assert!(request[0].content.contains(part), "{part} is missing");
        }
        assert!(request[1].content.contains("bridge.pdf") && note.is_none());
        answer(&mut app, "ok");

        // A long one is not sent completely, and the reply says so.
        let long = "Nothing happened that day. ".repeat(4000) + "The secret number is 77.";
        file(&mut app, None, "long.txt", document, long.as_bytes());
        let _ = send(&mut app, "What is the secret number?");
        let (request, note) = app.request(id).unwrap();
        assert!(request.last().unwrap().content.contains("number is 77"));
        assert!(request.iter().map(|m| m.content.len()).sum::<usize>() < 12_000);
        assert!(note.is_some());
        answer(&mut app, "77");
        assert_eq!(store.messages(id).unwrap().last().unwrap().read, note);

        let saved = store.messages(id).unwrap()[0].attachments[0].clone();
        let of_project = store.load().projects[0].files[0].clone();
        let _ = app.update(Message::Delete {
            item: Item::Project(study),
            with_chats: true,
        });
        assert!(store.read_file(&saved).is_err() && store.read_file(&of_project).is_err());
    }

    #[test]
    fn pictures_need_a_model_that_sees() {
        let (mut app, _) = app();
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(8, 8)
            .write_to(&mut jpeg, image::ImageFormat::Jpeg)
            .unwrap();
        file(
            &mut app,
            None,
            "cat.jpg",
            files::Kind::Picture,
            jpeg.get_ref(),
        );
        assert!(app.pending[0].thumbnail.is_some());
        app.input = text_editor::Content::with_text("What is this?");
        let _ = app.update(Message::Send);
        assert!(
            app.chats.is_empty() && app.pending.len() == 1,
            "nothing is lost"
        );
        assert_eq!(app.notice.as_ref().unwrap().retry, Some(Retry::Pictures));
        // The files stay while the user looks for a model.
        let _ = app.update(Message::Retry);
        assert_eq!((app.page, app.shelf), (Page::Models, Shelf::Vision));
        let _ = app.update(Message::Open(Page::New));
        assert_eq!(app.pending.len(), 1);

        let sees = Abilities {
            sees: true,
            thinks: false,
        };
        let _ = app.update(Message::AbilitiesFound([("big".into(), sees)].into()));
        let _ = app.update(Message::Send);
        let retry = app.notice.as_ref().unwrap().retry.clone();
        assert!(matches!(retry, Some(Retry::Use(model)) if model.name == "big"));
        let _ = app.update(Message::Retry);
        let job = app.jobs;
        let _ = app.update(Message::ModelLoaded {
            job,
            result: Ok(()),
        });
        let id = send(&mut app, "What is this?");
        assert_eq!(app.thumbnails.len(), 1);
        let request = app.request(id).unwrap().0;
        assert_eq!(request[1].images.len(), 1);
        // Another model still knows that there was a picture.
        app.settings.model = Some("small".into());
        let request = app.request(id).unwrap().0;
        assert!(request[1].images.is_empty() && request[1].content.contains("cat.jpg"));
    }

    #[test]
    fn a_message_can_be_changed_and_answered_again() {
        let (mut app, store) = app();
        let document = files::Kind::Document;
        file(&mut app, None, "a.txt", document, b"A");
        file(&mut app, None, "b.txt", document, b"B");
        let id = send(&mut app, "First");
        answer(&mut app, "1");
        let _ = app.update(Message::Again);
        assert!(app.job.is_some());
        answer(&mut app, "one");
        let messages = store.messages(id).unwrap();
        assert_eq!((messages.len(), messages[1].content.as_str()), (2, "one"));
        let _ = send(&mut app, "Second");
        answer(&mut app, "2");

        let _ = app.update(Message::Edit(0));
        assert_eq!((app.kept.len(), app.input.text().trim()), (2, "First"));
        let _ = app.update(Message::Escape);
        assert!(app.editing.is_none() && app.input.text().trim().is_empty());

        let _ = app.update(Message::Edit(0));
        let _ = app.update(Message::RemoveKept(1));
        let _ = send(&mut app, "Changed");
        answer(&mut app, "3");
        let new = store.messages(id).unwrap();
        assert_eq!((new.len(), new[0].content.as_str()), (2, "Changed"));
        assert_eq!(new[0].attachments, messages[0].attachments[..1]);
        assert!(store.read_file(&messages[0].attachments[0]).is_ok());
        assert!(store.read_file(&messages[0].attachments[1]).is_err());
    }

    #[test]
    fn thoughts_are_kept_apart_from_the_answer() {
        let (mut app, store) = app();
        let id = send(&mut app, "Hard question");
        event(&mut app, Event::Thinking("Let me ".into()));
        event(&mut app, Event::Thinking("see".into()));
        assert_eq!(app.job.as_ref().unwrap().phase, Phase::Thinking);
        answer(&mut app, "42");
        let reply = store.messages(id).unwrap().pop().unwrap();
        assert_eq!(reply.thinking.as_deref(), Some("Let me see"));
        assert_eq!(reply.content, "42");
        assert!(!app.request(id).unwrap().0[2].content.contains("see"));

        // Stopping while it thinks leaves nothing behind.
        let _ = send(&mut app, "Another");
        event(&mut app, Event::Thinking("Hm".into()));
        let _ = app.update(Message::Stop);
        assert_eq!(store.messages(id).unwrap().len(), 3);
        assert_eq!(app.open_chats[&id].messages.len(), 3);
    }

    #[test]
    fn chats_can_be_pinned_copied_and_found() {
        let (mut app, store) = app();
        file(&mut app, None, "a.txt", files::Kind::Document, b"A");
        let id = send(&mut app, "Tell me about volcanoes");
        answer(&mut app, "They are hot.");
        let _ = app.update(Message::Pin(id));
        let _ = app.update(Message::Duplicate(id));
        assert!(store.load().chats.iter().any(|c| c.pinned && c.id == id));
        assert_eq!(app.chats.len(), 2);
        let copy = app.chats[0].clone();
        assert!(copy.title.ends_with("(copy)") && app.page == Page::Chat(copy.id));
        let _ = app.update(Message::Delete {
            item: Item::Chat(id),
            with_chats: true,
        });
        let file = store.messages(copy.id).unwrap()[0].attachments[0].clone();
        assert!(store.read_file(&file).is_ok(), "the copy has its own file");

        let _ = app.update(Message::Search("hot".into()));
        let found = |search: &str| Message::SearchFound {
            search: search.into(),
            chats: vec![copy.id],
        };
        let _ = app.update(found("old search"));
        assert!(app.found.is_empty());
        let _ = app.update(found("hot"));
        assert_eq!(app.found, [copy.id]);
        let _ = app.update(Message::Escape);
        assert!(app.search.is_empty() && app.found.is_empty());
    }

    #[test]
    fn settings_reach_ollama() {
        let (mut app, _) = app();
        app.ram = Some(Ram {
            total: 16_000_000_000,
            free: 8_000_000_000,
        });
        let _ = app.update(Message::ComputerFound(Computer::default()));
        assert_eq!(app.client.context, 8192, "chosen for this computer");
        let _ = app.update(Message::OpenSettings);
        let _ = app.update(Message::SettingsContext(Context(Some(32768))));
        let _ = app.update(Message::SettingsCreativity(Creativity::Precise));
        let _ = app.update(Message::SaveSettings);
        assert_eq!(app.client.context, 32768);
        assert_eq!(app.client.temperature, Some(0.2));
    }

    use crate::buddy::{helper::Event as Pista, voice::Line};

    /// The mouse goes to something and stays there.
    fn hover(app: &mut App, hint: Hint) {
        let _ = app.update(Message::Helper(Pista::Over(hint)));
        // There is no way to look at the timer, so every number is tried.
        for visit in 0..100 {
            let _ = app.update(Message::Helper(Pista::Stayed(visit)));
        }
    }

    fn said(app: &App) -> Option<&'static str> {
        app.helper.said.as_ref().map(|said| said.line.name)
    }

    #[test]
    fn the_pista_explains_what_the_mouse_is_over() {
        let (mut app, _) = app();
        app.hush();
        hover(&mut app, Hint::new("send"));
        assert_eq!(said(&app), Some("send"));
        hover(&mut app, Hint::quant("q4_K_M"));
        assert_eq!(said(&app), Some("q4"));

        // Another page has other buttons, which must not be covered.
        let _ = app.update(Message::ShowModels(Shelf::Chat));
        assert_eq!(said(&app), None);

        // A click gives a joke or a tip, and the cross ends it.
        let _ = app.update(Message::Helper(Pista::Poke));
        assert!(said(&app).is_some());
        let _ = app.update(Message::Helper(Pista::Close));
        assert_eq!(said(&app), None);
    }

    #[test]
    fn the_pista_can_be_muted_and_sent_away() {
        let (mut app, store) = app();
        let _ = app.update(Message::Helper(Pista::Mute));
        assert_eq!(store.load().settings.volume, Volume::Off);
        let _ = app.update(Message::Helper(Pista::GoAway));
        assert!(!store.load().settings.helper);
        hover(&mut app, Hint::new("send"));
        assert_eq!(said(&app), None, "it is not there any more");

        let _ = app.update(Message::OpenSettings);
        let _ = app.update(Message::SettingsHelper(true));
        let _ = app.update(Message::SaveSettings);
        assert!(store.load().settings.helper);
    }

    #[test]
    fn the_pista_tells_news_and_gives_every_tip() {
        let (mut app, _) = app();
        app.hush();
        let more = ["big", "small", "new"].map(|name| Model {
            name: name.into(),
            size: 1,
            ..Model::default()
        });
        let _ = app.update(Message::ModelsFound(Ok(more.to_vec())));
        assert_eq!(said(&app), Some("model_ready"));

        app.ram = Some(Ram {
            total: 16_000_000_000,
            free: 8_000_000_000,
        });
        let _ = app.update(Message::ComputerFound(Computer::default()));
        let mut heard = std::collections::HashSet::new();
        for _ in 0..100 {
            let _ = app.update(Message::Helper(Pista::Poke));
            heard.extend(said(&app));
        }
        for line in ["tip_", "poke_"].iter().flat_map(|part| Line::all(part)) {
            assert!(heard.contains(line.name), "{} is never said", line.name);
        }
    }

    #[test]
    fn the_worker_shows_what_the_model_does() {
        let (mut app, _) = app();
        send(&mut app, "How far is it?");
        event(&mut app, Event::Loading);
        assert_eq!(app.job.as_ref().unwrap().mood, Mood::Loading);
        event(&mut app, Event::Loaded);
        assert_eq!(app.job.as_ref().unwrap().mood, Mood::Reading);
        event(
            &mut app,
            Event::Thinking("So 240 / 80 = 3 and 3 * 2 = 6".into()),
        );
        assert_eq!(app.job.as_ref().unwrap().mood, Mood::Counting);
        event(&mut app, Event::Text("Six".into()));
        assert_eq!(app.job.as_ref().unwrap().mood, Mood::Writing);
        answer(&mut app, " hours");
        assert_eq!(app.cheer.map(|(_, mood)| mood), Some(Mood::Done));
        let _ = app.update(Message::CheerOver);
        assert!(app.cheer.is_none());
    }

    fn picture() -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 90, 20, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn the_look_is_saved_or_forgotten() {
        let (mut app, store) = app();
        let _ = app.update(Message::OpenSettingsAt(Tab::Look));
        let forest = Look {
            theme: look::Theme::Forest,
            ..Look::default()
        };
        let _ = app.update(Message::SettingsLook(forest));
        let _ = app.update(Message::PicturePicked(
            PictureFor::Photo,
            Some(Ok(picture())),
        ));
        assert!(app.photo().is_some(), "it is shown before it is saved");
        assert_eq!(store.look_files().len(), 1);
        let _ = app.update(Message::CloseDialog);
        assert_eq!(app.settings.look, Look::default());
        assert!(app.photo().is_none());
        assert!(store.look_files().is_empty(), "nothing is left behind");

        let _ = app.update(Message::OpenSettingsAt(Tab::Look));
        let own = PictureFor::Background;
        let _ = app.update(Message::PicturePicked(own, Some(Ok(picture()))));
        let _ = app.update(Message::SaveSettings);
        let saved = store.load().settings.look;
        assert_eq!(saved.background, Background::Own);
        assert_eq!(store.look_files(), [saved.picture.unwrap()]);
    }

    #[test]
    fn projects_have_symbols_or_pictures() {
        let (mut app, store) = app();
        let id = new_project(&mut app, "Biology");
        let _ = app.update(Message::AskSymbol(id));
        let _ = app.update(Message::PickSymbol(id, "leaf"));
        assert!(app.dialog.is_none());
        assert_eq!(store.load().projects[0].symbol.as_deref(), Some("leaf"));

        let what = PictureFor::Project(id);
        let _ = app.update(Message::PicturePicked(what, Some(Ok(picture()))));
        assert!(store.load().projects[0].picture.is_some());
        assert_eq!(store.look_files().len(), 1);
        let _ = app.update(Message::PickSymbol(id, "rocket"));
        assert!(store.load().projects[0].picture.is_none());
        assert!(store.look_files().is_empty());

        let _ = app.update(Message::PicturePicked(what, Some(Ok(picture()))));
        let _ = app.update(Message::AskDelete(Item::Project(id)));
        let _ = app.update(Message::Delete {
            item: Item::Project(id),
            with_chats: false,
        });
        assert!(app.projects.is_empty());
        assert!(store.look_files().is_empty());
    }

    #[test]
    fn the_model_knows_the_user() {
        let (mut app, _) = app();
        let _ = app.update(Message::OpenSettings);
        app.about = text_editor::Content::with_text("I am a baker.");
        let _ = app.update(Message::SaveSettings);
        let id = send(&mut app, "Hello");
        assert!(
            app.request(id).unwrap().0[0]
                .content
                .contains("I am a baker.")
        );
    }
}
