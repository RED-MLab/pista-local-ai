//! Sending messages, receiving replies and switching models.

use crate::{
    app::{App, Message, Page},
    catalog,
    ollama::{ChatMessage, Event, Failure, Model, Problem},
    prompt::{shorten, system_prompt},
    server::Server,
    store::{self, Chat, Id, Role},
};
use iced::{
    Task,
    task::Handle,
    widget::{Id as WidgetId, markdown, operation, text_editor},
};
use std::time::Instant;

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

    /// Adds text to the reply, starting it if this is the first piece.
    fn append(&mut self, text: &str, model: &str) {
        if self.messages.last().is_none_or(|m| m.role == Role::User) {
            let mut reply = store::Message::new(Role::Assistant, String::new());
            reply.model = Some(model.to_owned());
            self.push(reply);
        }
        if let (Some(message), Some(Some(content))) =
            (self.messages.last_mut(), self.rendered.last_mut())
        {
            message.content.push_str(text);
            content.push_str(text);
        }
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
    /// Stops the work when it is dropped.
    _handle: Handle,
}

/// What the button on a notice does.
#[derive(Debug, Clone, PartialEq)]
pub enum Retry {
    Reply(Id),
    Load { old: Option<String>, new: Model },
    Models,
    Install(String),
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
        catalog::sees(model)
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
        let text = self.input.text().trim().to_owned();
        if text.is_empty() || self.job.is_some() {
            return Task::none();
        }
        if self.model().is_none() {
            if self.notice.is_none() && !self.is_starting() {
                self.notice = Some(self.no_model());
            }
            return Task::none();
        }
        let id = match self.page {
            Page::Chat(id) => id,
            Page::New | Page::Group(_) | Page::Models => {
                let id = store::new_id();
                self.chats.push(Chat {
                    id,
                    title: shorten(&text, 48),
                    group: self.draft.group,
                    mode: self.draft.mode,
                    tone: self.draft.tone.clone(),
                    updated: store::now(),
                });
                self.open_chats.insert(id, Conversation::default());
                if let Some(group) = self
                    .groups
                    .iter_mut()
                    .find(|g| Some(g.id) == self.draft.group && !g.expanded)
                {
                    group.expanded = true;
                    self.save_groups();
                }
                self.page = Page::Chat(id);
                id
            }
        };
        let Some(conversation) = self.open_chats.get_mut(&id) else {
            return Task::none();
        };
        conversation.push(store::Message::new(Role::User, text));
        self.input = text_editor::Content::new();
        self.touch(id);
        self.save_chat(id);
        Task::batch([self.ask(id, false), self.go_to_end()])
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
        let (Some(model), Some(messages)) = (self.model().cloned(), self.request(id)) else {
            return Task::none();
        };
        let number = self.next_job();
        let reply = self.client.chat(model.clone(), messages, ignore_ram);
        let (task, handle) =
            Task::run(reply, move |event| Message::Reply { job: number, event }).abortable();
        self.used_model = Some(model.name.clone());
        self.job = Some(Job {
            number,
            chat: Some(id),
            model,
            phase: Phase::Reading,
            started: Instant::now(),
            _handle: handle.abort_on_drop(),
        });
        task
    }

    /// What is sent to the model: the system prompt and all messages of the chat.
    pub(crate) fn request(&self, id: Id) -> Option<Vec<ChatMessage>> {
        let chat = self.chat(id)?;
        let system = ChatMessage {
            role: "system",
            content: system_prompt(&self.settings.name, chat.mode, &chat.tone),
        };
        let messages = self.open_chats.get(&id)?.messages.iter();
        let messages = messages.map(|m| ChatMessage {
            role: match m.role {
                Role::User => "user",
                Role::Assistant => "assistant",
            },
            content: m.content.clone(),
        });
        Some(std::iter::once(system).chain(messages).collect())
    }

    pub(crate) fn reply(&mut self, number: u64, event: Event) {
        let Some(job) = self.job.as_mut().filter(|j| j.number == number) else {
            return;
        };
        let Some(id) = job.chat else { return };
        match event {
            Event::Loading => job.phase = Phase::Loading,
            Event::Loaded => {
                job.phase = Phase::Reading;
                job.started = Instant::now();
            }
            Event::Thinking => job.phase = Phase::Thinking,
            Event::Text(text) => {
                job.phase = Phase::Writing;
                if let Some(conversation) = self.open_chats.get_mut(&id) {
                    conversation.append(&text, &job.model.name);
                }
            }
            Event::Done {
                tokens_per_second,
                cut_off,
            } => {
                let empty = job.phase != Phase::Writing;
                let note = cut_off.then_some("Cut off, because the model's memory is full");
                self.finish(note, tokens_per_second);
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
                self.fail(failure, Retry::Reply(id));
            }
        }
    }

    /// Ends the current job and saves what the model wrote.
    fn finish(&mut self, note: Option<&str>, tokens_per_second: Option<f64>) {
        let Some(job) = self.job.take() else { return };
        let Some(id) = job.chat else { return };
        if job.phase == Phase::Writing
            && let Some(reply) = self
                .open_chats
                .get_mut(&id)
                .and_then(Conversation::last_reply)
        {
            reply.note = note.map(str::to_owned);
            reply.tokens_per_second = tokens_per_second;
            self.save_chat(id);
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
                if let Some(conversation) = self.open_chats.get_mut(&id) {
                    conversation.drop_last_reply();
                }
                Task::batch([open, self.ask(id, ignore_ram), self.go_to_end()])
            }
            Some(Retry::Load { old, new }) => self.load_model(old, new, ignore_ram),
            Some(Retry::Models) => self.find_models(),
            Some(Retry::Install(tag)) => self.install(tag),
            _ => Task::none(),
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
    }

    pub(crate) fn save_chat(&mut self, id: Id) {
        if let (Some(chat), Some(conversation)) = (self.chat(id), self.open_chats.get(&id)) {
            let result = self.store.save_chat(chat, &conversation.messages);
            self.report("save the chat", result);
        }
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
