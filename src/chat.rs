//! Sending messages, receiving replies and switching models.

use crate::{
    app::{App, Message, Page},
    buddy::mood::{self, Mood},
    catalog::{self, Shelf},
    files::{self, Attachment, Contents, Kind, Reading},
    ollama::{ChatMessage, Event, Failure, Model, Problem},
    prompt::{shorten, system_prompt},
    server::Server,
    store::{self, Chat, Id, Role},
};
use base64::prelude::{BASE64_STANDARD, Engine};
use iced::{
    Task,
    task::Handle,
    widget::{Id as WidgetId, image, markdown, operation, text_editor},
};
use std::{path::PathBuf, time::Instant};

/// Only the newest pictures of a chat are sent, because each one fills the model's memory.
const PICTURES: usize = 4;

/// What is asked when the user only adds files.
const ONLY_FILES: &str = "Tell me what this is about.";

pub const INPUT: WidgetId = WidgetId::new("input");
pub const MESSAGES: WidgetId = WidgetId::new("messages");

/// The messages of a chat, with replies parsed as Markdown.
#[derive(Default)]
pub struct Conversation {
    pub messages: Vec<store::Message>,
    /// One for each message. The user's own text is shown as it is.
    pub rendered: Vec<Option<markdown::Content>>,
}

impl Conversation {
    pub fn new(messages: Vec<store::Message>) -> Self {
        let rendered = messages
            .iter()
            .map(|m| (m.role == Role::Assistant).then(|| markdown::Content::parse(&m.content)))
            .collect();
        Conversation { messages, rendered }
    }

    fn push(&mut self, message: store::Message) {
        self.rendered
            .push((message.role == Role::Assistant).then(markdown::Content::new));
        self.messages.push(message);
    }

    /// The reply that is being written. It starts with the first piece.
    fn start_reply(&mut self, model: &str) {
        if self.messages.last().is_none_or(|m| m.role == Role::User) {
            let mut reply = store::Message::new(Role::Assistant, String::new());
            reply.model = Some(model.to_owned());
            self.push(reply);
        }
    }

    /// Adds text to the reply.
    fn append(&mut self, text: &str, model: &str) {
        self.start_reply(model);
        if let (Some(message), Some(Some(content))) =
            (self.messages.last_mut(), self.rendered.last_mut())
        {
            message.content.push_str(text);
            content.push_str(text);
        }
    }

    /// Adds to what the model thinks before the reply.
    fn append_thought(&mut self, text: &str, model: &str) {
        self.start_reply(model);
        if let Some(reply) = self.messages.last_mut() {
            reply.thinking.get_or_insert_default().push_str(text);
        }
    }

    /// Removes the message at `index` and everything after it.
    fn cut(&mut self, index: usize) -> Vec<store::Message> {
        self.rendered.truncate(index);
        self.messages.split_off(index.min(self.messages.len()))
    }

    fn last_reply(&mut self) -> Option<&mut store::Message> {
        self.messages
            .last_mut()
            .filter(|m| m.role == Role::Assistant)
    }

    fn drop_last_reply(&mut self) {
        if self.last_reply().is_some() {
            self.messages.pop();
            self.rendered.pop();
        }
    }
}

/// What the model is doing right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Loading,
    Reading,
    Thinking,
    Writing,
}

/// Work that Ollama is doing for the app. There is never more than one.
pub struct Job {
    /// Tells late events of a stopped job apart from the current one.
    pub number: u64,
    /// The chat that gets the reply, or nothing when only a model is loaded.
    pub chat: Option<Id>,
    pub model: Model,
    pub phase: Phase,
    pub started: Instant,
    /// How much of long documents was sent.
    pub read: Option<String>,
    /// What the worker next to the send button does, and since when.
    pub mood: Mood,
    pub mood_since: Instant,
    /// Stops the work when it is dropped.
    _handle: Handle,
}

impl Job {
    /// Changes what the pista does. Thoughts jump around, so each mood stays for a moment.
    fn feel(&mut self, mood: Mood) {
        let thinks = self.phase == Phase::Thinking && self.mood.is_thinking();
        if mood == self.mood || (thinks && self.mood_since.elapsed().as_secs_f32() < 2.2) {
            return;
        }
        self.mood = mood;
        self.mood_since = Instant::now();
    }
}

/// Looks at a picture or reads, depending on what was sent.
fn reading_mood(conversation: &Conversation) -> Mood {
    let question = conversation.messages.iter().rfind(|m| m.role == Role::User);
    let sees = question.is_some_and(|m| m.attachments.iter().any(|a| a.kind == Kind::Picture));
    if sees { Mood::Looking } else { Mood::Reading }
}

/// What the button on a notice does.
#[derive(Debug, Clone, PartialEq)]
pub enum Retry {
    Reply(Id),
    Load {
        old: Option<String>,
        new: Model,
    },
    Models,
    Install(String),
    /// Look for models that understand pictures.
    Pictures,
    /// Take this model instead.
    Use(Model),
}

pub struct Notice {
    pub failure: Failure,
    pub retry: Option<Retry>,
}

impl From<Failure> for Notice {
    fn from(failure: Failure) -> Self {
        Notice {
            failure,
            retry: None,
        }
    }
}

/// A file that was added to the message being written. It is saved when the message is sent.
pub struct Pending {
    pub name: String,
    pub contents: Contents,
    pub thumbnail: Option<image::Handle>,
}

/// Makes a small picture for the screen.
pub(crate) fn thumbnail(jpeg: &[u8]) -> Option<image::Handle> {
    let small = ::image::load_from_memory(jpeg).ok()?.thumbnail(480, 360);
    let small = small.into_rgba8();
    let (width, height) = small.dimensions();
    Some(image::Handle::from_rgba(width, height, small.into_raw()))
}

/// The models that Ollama has.
#[derive(Default)]
pub enum Models {
    #[default]
    Unknown,
    /// The app started Ollama and waits for its first answer.
    Starting,
    /// Ollama could not be reached. The app keeps trying.
    Offline,
    Ready(Vec<Model>),
}

impl App {
    pub(crate) fn models(&self) -> &[Model] {
        match &self.models {
            Models::Ready(models) => models,
            _ => &[],
        }
    }

    pub(crate) fn model(&self) -> Option<&Model> {
        let name = self.settings.model.as_ref()?;
        self.models().iter().find(|m| m.name == *name)
    }

    /// Whether a model understands pictures.
    pub(crate) fn sees(&self, model: &str) -> bool {
        match self.abilities.get(model) {
            Some(abilities) => abilities.sees,
            None => catalog::sees(model),
        }
    }

    /// Whether a model can reason before it answers.
    pub(crate) fn thinks(&self, model: &str) -> bool {
        match self.abilities.get(model) {
            Some(abilities) => abilities.thinks,
            None => catalog::thinks(model),
        }
    }

    /// The chat on screen, if it has messages.
    pub(crate) fn conversation(&self) -> Option<(Id, &Conversation)> {
        match self.page {
            Page::Chat(id) => Some((id, self.open_chats.get(&id)?)),
            _ => None,
        }
    }

    pub(crate) fn find_models(&self) -> Task<Message> {
        let client = self.client.clone();
        Task::perform(async move { client.models().await }, Message::ModelsFound)
    }

    /// Asks Ollama what new models can do.
    pub(crate) fn find_abilities(&self) -> Task<Message> {
        let new = self.models().iter().map(|m| m.name.clone());
        let new: Vec<_> = new
            .filter(|name| !self.abilities.contains_key(name))
            .collect();
        if new.is_empty() {
            return Task::none();
        }
        let client = self.client.clone();
        Task::perform(
            async move { client.abilities(new).await },
            Message::AbilitiesFound,
        )
    }

    /// Starts Ollama if it is installed.
    fn start_ollama(&mut self) -> Result<(), Failure> {
        // Take the old one away first, so that there are never two.
        self.server = None;
        let program = (self.find_ollama)().ok_or_else(Failure::not_installed)?;
        let server = Server::start(&program, self.store.ollama_log())
            .map_err(|e| Failure::other("Ollama could not be started", e.to_string()))?;
        self.server = Some(server);
        Ok(())
    }

    /// Decides what to do when Ollama doesn't answer. `None` means that it is starting.
    fn offline(&mut self, failure: Failure) -> Option<Failure> {
        if failure.problem != Problem::NotRunning {
            return Some(failure);
        }
        if std::mem::take(&mut self.may_start) {
            return self.start_ollama().err();
        }
        match &mut self.server {
            Some(server) if !server.ready => server.problem(),
            _ if (self.find_ollama)().is_none() => Some(Failure::not_installed()),
            _ => Some(failure),
        }
    }

    pub(crate) fn models_found(&mut self, result: Result<Vec<Model>, Failure>) {
        match result {
            Ok(models) => {
                self.may_start = false;
                if let Some(server) = &mut self.server {
                    server.ready = true;
                }
                // The first time, choose the smallest model, which is the safest for the RAM.
                let known = |name: &String| models.iter().any(|m| m.name == *name);
                if !self.settings.model.as_ref().is_some_and(known)
                    && let Some(smallest) = models.iter().min_by_key(|m| m.size)
                {
                    self.settings.model = Some(smallest.name.clone());
                }
                self.models = Models::Ready(models);
                match &mut self.notice {
                    Some(notice) if notice.retry == Some(Retry::Models) => self.notice = None,
                    Some(notice) if notice.failure.problem == Problem::NotRunning => {
                        notice.failure =
                            Failure::other("Ollama is running again", "You can try again now.");
                    }
                    _ => {}
                }
            }
            // It can't answer while it is being installed.
            Err(_) if self.setup.is_some() => self.models = Models::Offline,
            Err(failure) => {
                let Some(failure) = self.offline(failure) else {
                    self.models = Models::Starting;
                    return;
                };
                match &mut self.notice {
                    // Keep the button for the message that could not be answered.
                    Some(notice) if notice.failure.problem == Problem::NotRunning => {
                        notice.failure = failure;
                    }
                    Some(notice) if notice.retry != Some(Retry::Models) => {}
                    _ => {
                        self.notice = Some(Notice {
                            failure,
                            retry: Some(Retry::Models),
                        });
                    }
                }
                self.models = Models::Offline;
            }
        }
    }

    pub(crate) fn pick_model(&mut self, new: Model) -> Task<Message> {
        if self.job.is_some() {
            return Task::none();
        }
        let old = self.settings.model.replace(new.name.clone());
        self.save_settings();
        self.load_model(old, new, false)
    }

    /// Takes `old` out of RAM, then loads `new`.
    fn load_model(&mut self, old: Option<String>, new: Model, ignore_ram: bool) -> Task<Message> {
        self.notice = None;
        let client = self.client.clone();
        let (number, model) = (self.next_job(), new.clone());
        let retry = Retry::Load {
            old: old.clone(),
            new: new.clone(),
        };
        let (task, handle) = Task::perform(
            async move { client.switch(old, new, ignore_ram).await },
            move |result| Message::ModelLoaded {
                job: number,
                result: result.map_err(|failure| (failure, retry.clone())),
            },
        )
        .abortable();
        self.used_model = Some(model.name.clone());
        self.job = Some(Job {
            number,
            chat: None,
            model,
            phase: Phase::Loading,
            started: Instant::now(),
            read: None,
            mood: Mood::Loading,
            mood_since: Instant::now(),
            _handle: handle.abort_on_drop(),
        });
        task
    }

    pub(crate) fn model_loaded(&mut self, job: u64, result: Result<(), (Failure, Retry)>) {
        if self.job.as_ref().is_none_or(|j| j.number != job) {
            return;
        }
        self.job = None;
        if let Err((failure, retry)) = result {
            self.fail(failure, retry);
        }
    }

    pub(crate) fn send(&mut self) -> Task<Message> {
        let mut text = self.input.text().trim().to_owned();
        let has_files = !self.pending.is_empty() || !self.kept.is_empty();
        if (text.is_empty() && !has_files) || self.job.is_some() || self.reading > 0 {
            return Task::none();
        }
        if self.model().is_none() {
            if self.notice.is_none() && !self.is_starting() {
                self.notice = Some(self.no_model());
            }
            return Task::none();
        }
        if self.has_pictures() && self.model().is_some_and(|m| !self.sees(&m.name)) {
            self.notice = Some(self.no_eyes());
            return Task::none();
        }
        if text.is_empty() {
            text = ONLY_FILES.to_owned();
        }
        let attachments = match self.save_pending() {
            Ok(attachments) => attachments,
            Err(e) => {
                self.report("save the files", Err(e));
                return Task::none();
            }
        };
        let id = match self.page {
            Page::Chat(id) => id,
            Page::New | Page::Project(_) | Page::Models | Page::Guide => {
                let id = store::new_id();
                self.chats.push(Chat {
                    id,
                    title: shorten(&text, 48),
                    project: self.draft.project,
                    mode: self.draft.mode,
                    tone: self.draft.tone.clone(),
                    pinned: false,
                    updated: store::now(),
                });
                self.open_chats.insert(id, Conversation::default());
                if let Some(project) = self
                    .projects
                    .iter_mut()
                    .find(|g| Some(g.id) == self.draft.project && !g.expanded)
                {
                    project.expanded = true;
                    self.save_projects();
                }
                self.page = Page::Chat(id);
                id
            }
        };
        let Some(conversation) = self.open_chats.get_mut(&id) else {
            return Task::none();
        };
        if let Some(index) = self.editing.take() {
            // The new version replaces the old one and what followed. Its own files stay.
            for old in conversation.cut(index) {
                let gone = |a: &Attachment| !attachments.contains(a);
                let files: Vec<_> = old.attachments.into_iter().filter(gone).collect();
                self.store.delete_files(&files);
            }
        }
        let mut message = store::Message::new(Role::User, text);
        message.attachments = attachments;
        conversation.push(message);
        self.load_thumbnails(id);
        self.input = text_editor::Content::new();
        self.touch(id);
        self.save_chat(id);
        Task::batch([self.ask(id, false), self.go_to_end()])
    }

    fn has_pictures(&self) -> bool {
        let pending = self.pending.iter().map(|p| p.contents.kind);
        let kept = self.kept.iter().map(|a| a.kind);
        pending.chain(kept).any(|kind| kind == Kind::Picture)
    }

    /// Says what to do when the picked model can't see pictures.
    fn no_eyes(&self) -> Notice {
        let name = self
            .model()
            .map_or_else(String::new, |m| crate::ollama::short_name(&m.name));
        let title = format!("{name} can't see pictures");
        let other = self.models().iter().find(|m| self.sees(&m.name));
        match other {
            Some(other) => Notice {
                failure: Failure::other(
                    title,
                    format!(
                        "{} can. Switch to it, then send your message again.",
                        crate::ollama::short_name(&other.name)
                    ),
                ),
                retry: Some(Retry::Use(other.clone())),
            },
            None => Notice {
                failure: Failure::other(
                    title,
                    "Only some models understand pictures. Install one of them, it is free. \
                     Documents work with every model.",
                ),
                retry: Some(Retry::Pictures),
            },
        }
    }

    /// Saves the files of the message that is being written.
    fn save_pending(&mut self) -> std::io::Result<Vec<Attachment>> {
        let mut saved = Vec::new();
        for file in &self.pending {
            match self.store.add_file(file.name.clone(), &file.contents) {
                Ok(attachment) => saved.push(attachment),
                Err(e) => {
                    self.store.delete_files(&saved);
                    return Err(e);
                }
            }
        }
        self.pending.clear();
        let mut all = std::mem::take(&mut self.kept);
        all.append(&mut saved);
        Ok(all)
    }

    /// Reads files in the background and adds them to the message, or to a project.
    pub(crate) fn add_files(&mut self, paths: Vec<PathBuf>, project: Option<Id>) -> Task<Message> {
        self.reading += paths.len();
        Task::batch(paths.into_iter().map(|path| {
            let name = path.file_name().map_or_else(
                || "File".to_owned(),
                |name| name.to_string_lossy().into_owned(),
            );
            let read = async move {
                let work = tokio::task::spawn_blocking(move || files::read(&path)).await;
                work.unwrap_or_else(|_| Err("It could not be read.".to_owned()))
            };
            Task::perform(read, move |result| Message::FileRead {
                name: name.clone(),
                project,
                result,
            })
        }))
    }

    pub(crate) fn file_read(
        &mut self,
        name: String,
        project: Option<Id>,
        result: Result<Contents, String>,
    ) {
        self.reading = self.reading.saturating_sub(1);
        let contents = match result {
            Ok(contents) => contents,
            Err(reason) => {
                let title = format!("“{}” could not be added", shorten(&name, 40));
                self.notice = Some(Failure::other(title, reason).into());
                return;
            }
        };
        let Some(project) = project else {
            let is_picture = contents.kind == Kind::Picture;
            self.pending.push(Pending {
                thumbnail: is_picture.then(|| thumbnail(&contents.data)).flatten(),
                name,
                contents,
            });
            return;
        };
        if contents.kind == Kind::Picture {
            self.notice = Some(
                Failure::other(
                    "Projects can only have documents",
                    "Add the picture to a message instead.",
                )
                .into(),
            );
            return;
        }
        match self.store.add_file(name, &contents) {
            Ok(file) => {
                if let Some(project) = self.projects.iter_mut().find(|p| p.id == project) {
                    project.files.push(file);
                }
                self.save_projects();
            }
            Err(e) => {
                self.report("save the file", Err(e));
            }
        }
    }

    /// Makes the small pictures for a chat that is on screen.
    fn load_thumbnails(&mut self, id: Id) {
        let Some(conversation) = self.open_chats.get(&id) else {
            return;
        };
        let all = conversation.messages.iter().flat_map(|m| &m.attachments);
        for picture in all.filter(|a| a.kind == Kind::Picture) {
            if !self.thumbnails.contains_key(&picture.file)
                && let Ok(jpeg) = self.store.read_file(picture)
                && let Some(small) = thumbnail(&jpeg)
            {
                self.thumbnails.insert(picture.file.clone(), small);
            }
        }
    }

    /// Whether the app still waits for Ollama's first answer.
    pub(crate) fn is_starting(&self) -> bool {
        matches!(self.models, Models::Unknown | Models::Starting)
    }

    fn no_model(&self) -> Notice {
        match self.models {
            Models::Ready(_) => Failure::other(
                "No models yet",
                "Get one on the Models page. It shows which ones suit this computer.",
            )
            .into(),
            _ => Notice {
                failure: Failure::not_running(),
                retry: Some(Retry::Models),
            },
        }
    }

    /// Asks the model to answer the last message of a chat.
    fn ask(&mut self, id: Id, ignore_ram: bool) -> Task<Message> {
        self.notice = None;
        let (Some(model), Some((messages, read))) = (self.model().cloned(), self.request(id))
        else {
            return Task::none();
        };
        let number = self.next_job();
        let think = self.thinks(&model.name).then_some(self.settings.think);
        let reply = self.client.chat(model.clone(), messages, think, ignore_ram);
        let (task, handle) =
            Task::run(reply, move |event| Message::Reply { job: number, event }).abortable();
        self.used_model = Some(model.name.clone());
        let reading = self.open_chats.get(&id).map_or(Mood::Reading, reading_mood);
        self.job = Some(Job {
            number,
            chat: Some(id),
            model,
            phase: Phase::Reading,
            started: Instant::now(),
            read,
            mood: reading,
            mood_since: Instant::now(),
            _handle: handle.abort_on_drop(),
        });
        task
    }

    /// What is sent to the model: the system prompt, the documents and all messages of the chat.
    /// It comes with a note for the user if only parts of the documents fit.
    pub(crate) fn request(&self, id: Id) -> Option<(Vec<ChatMessage>, Option<String>)> {
        let chat = self.chat(id)?;
        let messages = &self.open_chats.get(&id)?.messages;
        let project = chat.project.and_then(|p| self.project(p));
        let mut system = system_prompt(
            &self.settings.name,
            &self.settings.about,
            chat.mode,
            &chat.tone,
            project.map(|p| p.instructions.as_str()),
        );

        let of_project = project.into_iter().flat_map(|p| &p.files);
        let of_chat = messages.iter().flat_map(|m| &m.attachments);
        let documents: Vec<_> = of_project
            .chain(of_chat)
            .filter(|a| a.kind == Kind::Document)
            .filter_map(|a| {
                let text = String::from_utf8(self.store.read_file(a).ok()?).ok()?;
                Some((a.name.clone(), text))
            })
            .collect();
        // The question before is part of it, for messages like "And what else?".
        let questions = messages.iter().filter(|m| m.role == Role::User).rev();
        let question: Vec<_> = questions.take(2).map(|m| m.content.as_str()).collect();
        // The rest is for the conversation and the reply.
        let limit = self.client.context as usize * 45 / 100;
        let Reading { text, note } = files::select(&question.join("\n"), &documents, limit);
        if !text.is_empty() && note.is_none() {
            // This part stays the same for the whole chat, so the model reads it only once.
            system.push_str("\n\nThe user added these files. Use them when they help:\n\n");
            system.push_str(text.trim_end());
        }

        let sees = self.model().is_some_and(|m| self.sees(&m.name));
        let mut pictures = messages
            .iter()
            .flat_map(|m| &m.attachments)
            .filter(|a| a.kind == Kind::Picture)
            .count();
        let mut request = vec![ChatMessage::new("system", system)];
        for message in messages {
            let role = match message.role {
                Role::User => "user",
                Role::Assistant => "assistant",
            };
            let mut sent = ChatMessage::new(role, message.content.clone());
            for file in &message.attachments {
                let is_picture = file.kind == Kind::Picture;
                if is_picture {
                    pictures -= 1;
                    if sees
                        && pictures < PICTURES
                        && let Ok(jpeg) = self.store.read_file(file)
                    {
                        sent.images.push(BASE64_STANDARD.encode(jpeg));
                        continue;
                    }
                }
                let what = if is_picture { "picture" } else { "file" };
                sent.content = format!("[Added {what}: {}]\n{}", file.name, sent.content);
            }
            request.push(sent);
        }
        if note.is_some()
            && let Some(last) = request.last_mut()
        {
            last.content = format!(
                "The user's files are long. These are the parts that fit the message best. If the \
                 answer is not in them, say so.\n\n{text}The user's message:\n{}",
                last.content
            );
        }
        Some((request, note))
    }

    pub(crate) fn reply(&mut self, number: u64, event: Event) {
        let Some(job) = self.job.as_mut().filter(|j| j.number == number) else {
            return;
        };
        let Some(id) = job.chat else { return };
        let reading = self.open_chats.get(&id).map_or(Mood::Reading, reading_mood);
        match event {
            Event::Loading => {
                job.phase = Phase::Loading;
                job.feel(Mood::Loading);
            }
            Event::Loaded => {
                job.phase = Phase::Reading;
                job.feel(reading);
                job.started = Instant::now();
            }
            Event::Thinking(text) => {
                if job.phase != Phase::Thinking {
                    job.phase = Phase::Thinking;
                    job.started = Instant::now();
                }
                if let Some(conversation) = self.open_chats.get_mut(&id) {
                    conversation.append_thought(&text, &job.model.name);
                    let thoughts = conversation.last_reply().and_then(|r| r.thinking.as_ref());
                    job.feel(mood::from_thoughts(thoughts.map_or("", |t| t)));
                }
            }
            Event::Text(text) => {
                job.phase = Phase::Writing;
                if let Some(conversation) = self.open_chats.get_mut(&id) {
                    conversation.append(&text, &job.model.name);
                    // Inside of a code block it writes code.
                    let code = conversation
                        .last_reply()
                        .is_some_and(|r| r.content.matches("```").count() % 2 == 1);
                    job.feel(if code { Mood::Coding } else { Mood::Writing });
                }
            }
            Event::Done {
                tokens_per_second,
                cut_off,
            } => {
                let empty = job.phase != Phase::Writing;
                let note = cut_off.then_some("Cut off, because the model's memory is full");
                self.finish(note, tokens_per_second);
                self.cheer = Some((id, if empty { Mood::Puzzled } else { Mood::Done }));
                if empty {
                    self.notice = Some(Notice {
                        failure: Failure::other(
                            "The model gave an empty reply",
                            "Try again, or write your message in another way.",
                        ),
                        retry: Some(Retry::Reply(id)),
                    });
                }
            }
            Event::Failed(failure) => {
                self.finish(Some("Not finished"), None);
                self.cheer = Some((id, Mood::Oops));
                self.fail(failure, Retry::Reply(id));
            }
        }
    }

    /// Ends the current job and saves what the model wrote.
    fn finish(&mut self, note: Option<&str>, tokens_per_second: Option<f64>) {
        let Some(job) = self.job.take() else { return };
        let Some(id) = job.chat else { return };
        if let Some(conversation) = self.open_chats.get_mut(&id) {
            if job.phase == Phase::Writing {
                if let Some(reply) = conversation.last_reply() {
                    reply.note = note.map(str::to_owned);
                    reply.tokens_per_second = tokens_per_second;
                    reply.read = job.read;
                    self.save_chat(id);
                }
            } else {
                // Thoughts without an answer are not worth keeping.
                conversation.drop_last_reply();
            }
        }
        self.close_other_chats();
    }

    pub(crate) fn fail(&mut self, failure: Failure, retry: Retry) {
        if failure.problem == Problem::NotRunning {
            self.models = Models::Offline;
        }
        self.notice = Some(Notice {
            failure,
            retry: Some(retry),
        });
    }

    /// The Stop button. Dropping the job closes the connection, which stops Ollama too.
    pub(crate) fn stop(&mut self) {
        self.finish(Some("Stopped"), None);
    }

    pub(crate) fn retry(&mut self) -> Task<Message> {
        let Some(notice) = self.notice.take() else {
            return Task::none();
        };
        // The user saw the warning and wants to go on.
        let ignore_ram = notice.failure.problem == Problem::RamWarning;
        self.may_start = matches!(self.models, Models::Offline);
        match notice.retry {
            Some(Retry::Reply(id)) if self.chat(id).is_some() => {
                let open = self.open(Page::Chat(id));
                if self.models().is_empty() {
                    // Ollama was away. Find the models first, the question is still there.
                    self.notice = Some(Notice { ..notice });
                    return Task::batch([open, self.find_models()]);
                }
                Task::batch([open, self.answer(id, ignore_ram)])
            }
            Some(Retry::Pictures) => {
                // The message stays in the input.
                self.shelf = Shelf::Vision;
                self.show(Page::Models)
            }
            Some(Retry::Use(model)) => self.pick_model(model),
            Some(Retry::Load { old, new }) => self.load_model(old, new, ignore_ram),
            Some(Retry::Models) => self.find_models(),
            Some(Retry::Install(tag)) => self.install(tag),
            _ => Task::none(),
        }
    }

    /// Asks for a new reply to the last message.
    fn answer(&mut self, id: Id, ignore_ram: bool) -> Task<Message> {
        if let Some(conversation) = self.open_chats.get_mut(&id) {
            conversation.drop_last_reply();
        }
        Task::batch([self.ask(id, ignore_ram), self.go_to_end()])
    }

    /// The "Answer again" button.
    pub(crate) fn again(&mut self) -> Task<Message> {
        match self.page {
            Page::Chat(id) if self.job.is_none() && self.model().is_some() => {
                self.answer(id, false)
            }
            _ => Task::none(),
        }
    }

    /// Puts an old message back into the input.
    pub(crate) fn edit(&mut self, index: usize) -> Task<Message> {
        let message = self
            .conversation()
            .and_then(|(_, c)| c.messages.get(index))
            .filter(|m| m.role == Role::User && self.job.is_none());
        let Some(message) = message else {
            return Task::none();
        };
        let (text, files) = (message.content.clone(), message.attachments.clone());
        self.editing = Some(index);
        self.kept = files;
        self.pending.clear();
        self.input = text_editor::Content::with_text(&text);
        self.input
            .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
        operation::focus(INPUT)
    }

    pub(crate) fn stop_editing(&mut self) {
        if self.editing.take().is_some() {
            self.kept.clear();
            self.pending.clear();
            self.input = text_editor::Content::new();
        }
    }

    pub(crate) fn go_to_end(&mut self) -> Task<Message> {
        self.at_end = true;
        operation::snap_to_end(MESSAGES)
    }

    /// Reads the messages of a chat. Returns whether it worked.
    pub(crate) fn read_chat(&mut self, id: Id) -> bool {
        if self.open_chats.contains_key(&id) {
            return true;
        }
        match self.store.messages(id) {
            Ok(messages) => {
                self.open_chats.insert(id, Conversation::new(messages));
                self.load_thumbnails(id);
                true
            }
            Err(e) => {
                self.notice =
                    Some(Failure::other("This chat could not be opened", format!("{e}")).into());
                false
            }
        }
    }

    /// Keeps only the chat on screen and the one that gets a reply in memory.
    pub(crate) fn close_other_chats(&mut self) {
        let busy = self.job.as_ref().and_then(|j| j.chat);
        let page = self.page;
        self.open_chats
            .retain(|id, _| Page::Chat(*id) == page || Some(*id) == busy);
        let open = &self.open_chats;
        self.thumbnails.retain(|file, _| {
            let messages = open.values().flat_map(|c| &c.messages);
            messages
                .flat_map(|m| &m.attachments)
                .any(|a| a.file == *file)
        });
    }

    pub(crate) fn save_chat(&mut self, id: Id) {
        if let (Some(chat), Some(conversation)) = (self.chat(id), self.open_chats.get(&id)) {
            let result = self.store.save_chat(chat, &conversation.messages);
            self.report("save the chat", result);
        }
    }

    /// Makes a second chat with the same messages.
    pub(crate) fn duplicate(&mut self, id: Id) -> Task<Message> {
        let (Some(mut chat), Ok(mut messages)) = (self.chat(id).cloned(), self.store.messages(id))
        else {
            return Task::none();
        };
        chat.id = store::new_id();
        chat.title = format!("{} (copy)", shorten(&chat.title, 60));
        chat.updated = store::now();
        chat.pinned = false;
        for message in &mut messages {
            // Each chat has its own files, so that deleting one doesn't hurt the other.
            let files = message.attachments.iter();
            message.attachments = files.filter_map(|a| self.store.copy_file(a).ok()).collect();
        }
        let result = self.store.save_chat(&chat, &messages);
        if !self.report("copy the chat", result) {
            return Task::none();
        }
        let page = Page::Chat(chat.id);
        self.chats.insert(0, chat);
        self.open(page)
    }

    /// Asks where to save a chat, and writes it as a Markdown file.
    pub(crate) fn export(&mut self, id: Id) -> Task<Message> {
        let (Some(chat), Ok(messages)) = (self.chat(id), self.store.messages(id)) else {
            return Task::none();
        };
        let text = markdown_file(&chat.title, &messages);
        let safe: String = chat
            .title
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect();
        let name = match shorten(&safe, 50).trim_end_matches('…').trim() {
            "" => "Chat.md".to_owned(),
            name => format!("{name}.md"),
        };
        let save = async move {
            let window = rfd::AsyncFileDialog::new()
                .set_title("Save the chat")
                .set_file_name(name)
                .add_filter("Markdown", &["md"]);
            match window.save_file().await {
                Some(file) => std::fs::write(file.path(), text).map_err(|e| e.to_string()),
                None => Ok(()),
            }
        };
        Task::perform(save, Message::Exported)
    }

    /// Moves a chat to the top of the list.
    fn touch(&mut self, id: Id) {
        if let Some(index) = self.chats.iter().position(|c| c.id == id) {
            let mut chat = self.chats.remove(index);
            chat.updated = store::now();
            self.chats.insert(0, chat);
        }
    }

    pub(crate) fn next_job(&mut self) -> u64 {
        self.jobs += 1;
        self.jobs
    }
}

/// A chat as text that every editor can open.
fn markdown_file(title: &str, messages: &[store::Message]) -> String {
    let mut text = format!("# {title}\n");
    for message in messages {
        let who = match (message.role, &message.model) {
            (Role::User, _) => "You".to_owned(),
            (Role::Assistant, Some(model)) => crate::ollama::short_name(model),
            (Role::Assistant, None) => "Assistant".to_owned(),
        };
        text.push_str(&format!("\n## {who}\n\n"));
        for file in &message.attachments {
            text.push_str(&format!("*File: {}*\n\n", file.name));
        }
        text.push_str(message.content.trim());
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chats_can_be_read_elsewhere() {
        let mut reply = store::Message::new(Role::Assistant, "**Hello**\n".into());
        reply.model = Some("llama3.2:3b".into());
        let messages = [store::Message::new(Role::User, "Hi".into()), reply];
        assert_eq!(
            markdown_file("Greetings", &messages),
            "# Greetings\n\n## You\n\nHi\n\n## Llama 3.2 3B\n\n**Hello**\n"
        );
    }
}
