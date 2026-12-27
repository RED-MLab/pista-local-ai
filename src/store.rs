//! Saving and loading everything as JSON files.
//!
//! ```text
//! ~/.local/share/pista-local-ai/
//!   settings.json      name, model, default mode and tones, layout
//!   groups.json        the projects in the sidebar, which were called groups before
//!   chats/<id>.json    one file per chat, with its messages
//!   files/             the text of added documents, and small copies of pictures
//!   look/              the background, the photo and the pictures of projects
//!   ollama.log         what Ollama printed, when the app started it
//! ```
//!
//! Only the chat that is open has its messages in memory.

use crate::{
    buddy::{voice::Volume, worker::Worker},
    files::{Attachment, Contents},
    look::Look,
    prompt::{Mode, Tone},
    system::{self, Correction},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

pub type Id = u64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// What the model should call the user.
    pub name: String,
    /// What every new answer should keep in mind about the user.
    pub about: String,
    pub model: Option<String>,
    /// The mode and tone that new chats start with.
    pub mode: Mode,
    pub tone: Tone,
    /// Tones the user wrote.
    pub custom_tones: Vec<Tone>,
    /// How long to wait for Ollama before giving up.
    pub timeout_minutes: u64,
    pub sidebar_hidden: bool,
    pub width: Width,
    /// RAM and graphics memory that the user typed in.
    pub hardware: Correction,
    /// How many tokens a model can keep in mind. Without a number, the app picks one.
    pub context: Option<u32>,
    pub creativity: Creativity,
    /// Whether models that can reason do it before they answer.
    pub think: bool,
    pub look: Look,
    /// Whether a small figure next to the send button shows what the model is doing, and which one.
    pub worker: bool,
    pub figure: Worker,
    /// Whether a pista in the corner explains things, and how loud.
    pub helper: bool,
    pub volume: Volume,
    /// Whether the pista has said hello.
    pub met: bool,
}

/// How much the model varies its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Creativity {
    Precise,
    #[default]
    Balanced,
    Creative,
}

impl Creativity {
    pub const ALL: [Creativity; 3] = [
        Creativity::Precise,
        Creativity::Balanced,
        Creativity::Creative,
    ];

    /// The number for Ollama, or `None` for what the model's makers chose.
    pub fn temperature(self) -> Option<f32> {
        match self {
            Creativity::Precise => Some(0.2),
            Creativity::Balanced => None,
            Creativity::Creative => Some(1.2),
        }
    }
}

impl fmt::Display for Creativity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

/// How wide the column with the messages may become.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Width {
    Narrow,
    #[default]
    Medium,
    Wide,
    Full,
}

impl Width {
    pub const ALL: [Width; 4] = [Width::Narrow, Width::Medium, Width::Wide, Width::Full];

    pub fn pixels(self) -> f32 {
        match self {
            Width::Narrow => 620.0,
            Width::Medium => 760.0,
            Width::Wide => 980.0,
            Width::Full => f32::INFINITY,
        }
    }
}

impl fmt::Display for Width {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            name: String::new(),
            about: String::new(),
            model: None,
            mode: Mode::default(),
            tone: Tone::default(),
            custom_tones: Vec::new(),
            timeout_minutes: 5,
            sidebar_hidden: false,
            width: Width::default(),
            hardware: Correction::default(),
            context: None,
            creativity: Creativity::default(),
            think: false,
            look: Look::default(),
            worker: true,
            figure: Worker::default(),
            helper: true,
            volume: Volume::default(),
            met: false,
        }
    }
}

/// Chats that belong together, with instructions and files that all of them know.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: Id,
    pub name: String,
    /// Whether its chats are listed in the sidebar.
    #[serde(default)]
    pub expanded: bool,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub files: Vec<Attachment>,
    /// The name of its symbol, or a file with a picture in the folder `look`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens_per_second: Option<f64>,
    /// Why the reply is not complete, if it isn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// What the model thought before it answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
    /// How much of long documents the model read for this reply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
}

impl Message {
    pub fn new(role: Role, content: String) -> Self {
        Message {
            role,
            content,
            model: None,
            tokens_per_second: None,
            note: None,
            thinking: None,
            read: None,
            attachments: Vec::new(),
        }
    }
}

/// Everything about a chat except its messages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chat {
    pub id: Id,
    pub title: String,
    /// Files still say "group", so that chats from older versions stay in their project.
    #[serde(default, rename = "group")]
    pub project: Option<Id>,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub tone: Tone,
    /// Whether it stays at the top of the sidebar.
    #[serde(default)]
    pub pinned: bool,
    /// Unix time in seconds.
    #[serde(default)]
    pub updated: u64,
}

#[derive(Serialize)]
struct ChatFileRef<'a> {
    #[serde(flatten)]
    chat: &'a Chat,
    messages: &'a [Message],
}

#[derive(Deserialize)]
struct MessagesOnly {
    #[serde(default)]
    messages: Vec<Message>,
}

/// What was read from disk at startup.
#[derive(Debug, Default)]
pub struct Loaded {
    pub settings: Settings,
    pub projects: Vec<Project>,
    /// Newest first.
    pub chats: Vec<Chat>,
    /// Files that could not be read. They are kept, never overwritten.
    pub problems: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Store { dir }
    }

    /// `~/.local/share/pista-local-ai`, `~/Library/Application Support/pista-local-ai` on a Mac, or
    /// `%LOCALAPPDATA%\pista-local-ai` on Windows. The app was called Local Chat before, so on the
    /// first start the chats and settings move over from the old folder.
    pub fn default_dir() -> PathBuf {
        let data = system::data_dir();
        move_old_data(&data.join("local-chat"), data.join("pista-local-ai"))
    }

    /// Where Ollama's messages go when the app starts it.
    pub fn ollama_log(&self) -> PathBuf {
        self.dir.join("ollama.log")
    }

    pub fn load(&self) -> Loaded {
        let mut problems = Vec::new();
        let settings = self.read_or_set_aside("settings.json", &mut problems);
        let projects: Vec<Project> = self.read_or_set_aside("groups.json", &mut problems);
        let mut chats = Vec::new();
        for entry in fs::read_dir(self.dir.join("chats"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            match read::<Chat>(&path) {
                Ok(chat) if path == self.chat_path(chat.id) => chats.push(chat),
                Ok(_) => problems.push(format!("{} has the wrong name", path.display())),
                Err(e) => problems.push(format!("{}: {e}", path.display())),
            }
        }
        // A chat whose project is gone must stay reachable.
        for chat in &mut chats {
            if chat
                .project
                .is_some_and(|id| projects.iter().all(|g| g.id != id))
            {
                chat.project = None;
            }
        }
        chats.sort_by_key(|c| std::cmp::Reverse((c.updated, c.id)));
        Loaded {
            settings,
            projects,
            chats,
            problems,
        }
    }

    /// Only the size of everything, which is needed before the window opens.
    pub fn zoom(&self) -> f32 {
        read::<Settings>(&self.dir.join("settings.json"))
            .unwrap_or_default()
            .look
            .zoom()
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        self.write("settings.json", settings)
    }

    pub fn save_projects(&self, projects: &[Project]) -> io::Result<()> {
        self.write("groups.json", &projects)
    }

    pub fn save_chat(&self, chat: &Chat, messages: &[Message]) -> io::Result<()> {
        self.write(
            &format!("chats/{}.json", chat.id),
            &ChatFileRef { chat, messages },
        )
    }

    pub fn messages(&self, id: Id) -> io::Result<Vec<Message>> {
        read::<MessagesOnly>(&self.chat_path(id)).map(|f| f.messages)
    }

    /// Deletes a chat together with its documents and pictures.
    pub fn delete_chat(&self, id: Id) -> io::Result<()> {
        for message in self.messages(id).unwrap_or_default() {
            self.delete_files(&message.attachments);
        }
        match fs::remove_file(self.chat_path(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// The chats in `ids` that have all words of `search` in one of their messages.
    pub fn search(&self, ids: &[Id], search: &str) -> Vec<Id> {
        let search = search.to_lowercase();
        let words: Vec<_> = search.split_whitespace().collect();
        let has_all = |message: &Message| {
            let text = message.content.to_lowercase();
            words.iter().all(|w| text.contains(w))
        };
        ids.iter()
            .copied()
            .filter(|id| self.messages(*id).is_ok_and(|m| m.iter().any(has_all)))
            .collect()
    }

    /// Keeps a copy of a file that the user added.
    pub fn add_file(&self, name: String, contents: &Contents) -> io::Result<Attachment> {
        let file = format!("{}.{}", new_id(), contents.extension());
        self.write_bytes(&format!("files/{file}"), &contents.data)?;
        Ok(Attachment {
            name,
            kind: contents.kind,
            file,
            tokens: contents.tokens,
        })
    }

    pub fn read_file(&self, attachment: &Attachment) -> io::Result<Vec<u8>> {
        fs::read(self.file_path(attachment))
    }

    pub fn copy_file(&self, attachment: &Attachment) -> io::Result<Attachment> {
        let contents = Contents {
            kind: attachment.kind,
            data: self.read_file(attachment)?,
            tokens: attachment.tokens,
        };
        self.add_file(attachment.name.clone(), &contents)
    }

    /// Files that are gone already are fine.
    pub fn delete_files(&self, attachments: &[Attachment]) {
        for attachment in attachments {
            let _ = fs::remove_file(self.file_path(attachment));
        }
    }

    /// Saves a picture for the look of the app and returns the name of its file.
    pub fn add_look(&self, bytes: &[u8], ending: &str) -> io::Result<String> {
        let file = format!("{}.{ending}", new_id());
        self.write_bytes(&format!("look/{file}"), bytes)?;
        Ok(file)
    }

    pub fn read_look(&self, file: &str) -> io::Result<Vec<u8>> {
        let name = Path::new(file).file_name().unwrap_or_default();
        fs::read(self.dir.join("look").join(name))
    }

    /// Deletes the pictures that nothing uses any more.
    pub fn clean_look(&self, used: &[&str]) {
        let Ok(files) = fs::read_dir(self.dir.join("look")) else {
            return;
        };
        for file in files.flatten() {
            let name = file.file_name();
            if !used.iter().any(|u| name == **u) {
                let _ = fs::remove_file(file.path());
            }
        }
    }

    #[cfg(test)]
    pub fn look_files(&self) -> Vec<String> {
        let files = fs::read_dir(self.dir.join("look")).into_iter().flatten();
        files
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect()
    }

    /// Only the last part of the name is used, so it can't lead out of the folder.
    fn file_path(&self, attachment: &Attachment) -> PathBuf {
        let name = Path::new(&attachment.file).file_name();
        self.dir.join("files").join(name.unwrap_or_default())
    }

    fn chat_path(&self, id: Id) -> PathBuf {
        self.dir.join(format!("chats/{id}.json"))
    }

    /// Reads a file. A damaged one is renamed so that the next save can't destroy it.
    fn read_or_set_aside<T: DeserializeOwned + Default>(
        &self,
        name: &str,
        problems: &mut Vec<String>,
    ) -> T {
        let path = self.dir.join(name);
        match read(&path) {
            Ok(value) => value,
            Err(e) if e.kind() == io::ErrorKind::NotFound => T::default(),
            Err(e) => {
                let kept = self.dir.join(format!("{name}.damaged-{}", now()));
                let _ = fs::rename(&path, &kept);
                problems.push(format!("{name}: {e}. Kept as {}", kept.display()));
                T::default()
            }
        }
    }

    /// Writes to a temporary file first, so a crash never leaves a half-written one.
    fn write<T: Serialize>(&self, name: &str, value: &T) -> io::Result<()> {
        self.write_bytes(name, &serde_json::to_vec_pretty(value)?)
    }

    fn write_bytes(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.dir.join(name);
        if let Some(parent) = path.parent() {
            system::create_private_dir(parent)?;
        }
        let temp = path.with_extension("tmp");
        fs::write(&temp, bytes)?;
        fs::rename(&temp, &path)
    }
}

/// Moves everything from `old` to `new`, unless `new` is already there. Returns the folder to use.
fn move_old_data(old: &Path, new: PathBuf) -> PathBuf {
    if new.exists() || !old.is_dir() {
        return new;
    }
    match fs::rename(old, &new) {
        Ok(()) => new,
        // Keep using the old folder, so that nothing seems to be lost. The next start tries again.
        Err(_) => old.to_owned(),
    }
}

fn read<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

/// Unix time in seconds.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A new id, based on the time so that ids are unique across restarts.
pub fn new_id() -> Id {
    static LAST: Mutex<Id> = Mutex::new(0);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    *last = millis.max(*last + 1);
    *last
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        let dir = std::env::temp_dir().join(format!(
            "pista-local-ai-test-{}-{}",
            std::process::id(),
            new_id()
        ));
        Store::new(dir)
    }

    fn chat(id: Id, updated: u64, project: Option<Id>) -> Chat {
        Chat {
            id,
            title: format!("Chat {id}"),
            project,
            mode: Mode::Education,
            tone: Tone("like a pirate".into()),
            pinned: id == 1,
            updated,
        }
    }

    #[test]
    fn everything_survives_a_restart() {
        let s = store();
        let settings = Settings {
            name: "Sara".into(),
            sidebar_hidden: true,
            width: Width::Full,
            model: Some("m:1b".into()),
            custom_tones: vec![Tone("like a pirate".into())],
            ..Settings::default()
        };
        let projects = vec![Project {
            id: 7,
            name: "Study".into(),
            expanded: true,
            instructions: "Use British spelling.".into(),
            files: Vec::new(),
            symbol: Some("leaf".into()),
            picture: None,
        }];
        let mut reply = Message::new(Role::Assistant, "**Hi**".into());
        reply.tokens_per_second = Some(12.5);
        let messages = vec![Message::new(Role::User, "Hello".into()), reply];
        s.save_settings(&settings).unwrap();
        s.save_projects(&projects).unwrap();
        s.save_chat(&chat(1, 10, Some(7)), &messages).unwrap();
        s.save_chat(&chat(2, 20, None), &[]).unwrap();

        let loaded = s.load();
        assert_eq!(loaded.settings, settings);
        assert_eq!(loaded.projects, projects);
        assert_eq!(loaded.chats, vec![chat(2, 20, None), chat(1, 10, Some(7))]);
        assert_eq!(s.messages(1).unwrap(), messages);
        assert!(loaded.problems.is_empty());

        s.delete_chat(1).unwrap();
        s.delete_chat(1).unwrap();
        assert_eq!(s.load().chats.len(), 1);
        fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn groups_from_older_versions_are_projects_now() {
        let s = store();
        fs::create_dir_all(s.dir.join("chats")).unwrap();
        fs::write(s.dir.join("groups.json"), r#"[{"id":7,"name":"Study"}]"#).unwrap();
        let old = r#"{"id":1,"title":"A","group":7,"messages":[{"role":"user","content":"Hi"}]}"#;
        fs::write(s.dir.join("chats/1.json"), old).unwrap();
        let loaded = s.load();
        assert_eq!(loaded.projects[0].name, "Study");
        assert_eq!(loaded.chats[0].project, Some(7));
        assert_eq!(s.messages(1).unwrap()[0].content, "Hi");
        fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn files_belong_to_their_chat() {
        let s = store();
        let contents = Contents {
            kind: crate::files::Kind::Document,
            data: b"The bridge is red.".to_vec(),
            tokens: 5,
        };
        let file = s.add_file("bridge.pdf".into(), &contents).unwrap();
        let copy = s.copy_file(&file).unwrap();
        assert!(copy.file != file.file && s.read_file(&copy).unwrap() == contents.data);
        let mut message = Message::new(Role::User, "What colour is the Bridge?".into());
        message.attachments.push(file.clone());
        s.save_chat(&chat(1, 1, None), &[message]).unwrap();
        s.save_chat(&chat(2, 2, None), &[]).unwrap();
        assert_eq!(s.search(&[1, 2, 3], "bridge COLOUR"), [1]);

        s.delete_chat(1).unwrap();
        assert!(s.read_file(&file).is_err(), "it goes with its chat");
        assert!(s.read_file(&copy).is_ok());
        let sneaky = Attachment {
            file: "../settings.json".into(),
            ..copy
        };
        s.save_settings(&Settings::default()).unwrap();
        s.delete_files(&[sneaky]);
        assert!(s.dir.join("settings.json").exists());
        fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn first_start_is_empty_and_quiet() {
        let loaded = store().load();
        assert_eq!(loaded.settings, Settings::default());
        assert!(loaded.chats.is_empty() && loaded.problems.is_empty());
    }

    #[test]
    fn damaged_files_are_reported_and_kept() {
        let s = store();
        s.save_chat(&chat(1, 1, Some(99)), &[]).unwrap();
        fs::write(s.dir.join("settings.json"), "{ not json").unwrap();
        fs::write(s.dir.join("chats/5.json"), "").unwrap();
        let loaded = s.load();
        assert_eq!(loaded.problems.len(), 2);
        assert_eq!(loaded.chats.len(), 1);
        assert_eq!(loaded.chats[0].project, None, "its project does not exist");
        s.save_settings(&Settings::default()).unwrap();
        let kept = fs::read_dir(&s.dir)
            .unwrap()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().contains("damaged"))
            .unwrap();
        assert_eq!(fs::read_to_string(kept.path()).unwrap(), "{ not json");
        assert!(s.dir.join("chats/5.json").exists());
        fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn chats_from_the_old_app_move_over_once() {
        let dir = store().dir;
        let (old, new) = (dir.join("local-chat"), dir.join("pista-local-ai"));
        assert_eq!(move_old_data(&old, new.clone()), new, "nothing to move");
        assert!(!new.exists());

        let old_store = Store::new(old.clone());
        old_store.save_chat(&chat(1, 1, None), &[]).unwrap();
        let settings = Settings {
            name: "Sara".into(),
            ..Settings::default()
        };
        old_store.save_settings(&settings).unwrap();
        assert_eq!(move_old_data(&old, new.clone()), new);
        assert!(!old.exists());
        let loaded = Store::new(new.clone()).load();
        assert_eq!((loaded.settings, loaded.chats.len()), (settings, 1));

        // Both exist: the new one is never touched.
        old_store.save_chat(&chat(2, 2, None), &[]).unwrap();
        assert_eq!(move_old_data(&old, new.clone()), new);
        assert_eq!(Store::new(new).load().chats.len(), 1);
        assert_eq!(old_store.load().chats.len(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_folder_that_cannot_move_is_still_used() {
        let dir = store().dir;
        let old = dir.join("local-chat");
        fs::create_dir_all(&old).unwrap();
        // The place for the new folder doesn't exist, so moving fails.
        assert_eq!(move_old_data(&old, dir.join("missing/pista-local-ai")), old);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn ids_never_repeat() {
        let ids: Vec<_> = (0..1000).map(|_| new_id()).collect();
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
    }
}
