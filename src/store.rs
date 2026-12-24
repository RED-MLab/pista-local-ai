//! Saving and loading everything as JSON files.
//!
//! ```text
//! ~/.local/share/pista-local-ai/
//!   settings.json      name, model, default mode and tones, layout
//!   groups.json        the groups in the sidebar
//!   chats/<id>.json    one file per chat, with its messages
//!   ollama.log         what Ollama printed, when the app started it
//! ```
//!
//! Only the chat that is open has its messages in memory.

use crate::prompt::{Mode, Tone};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub type Id = u64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// What the model should call the user.
    pub name: String,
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
            model: None,
            mode: Mode::default(),
            tone: Tone::default(),
            custom_tones: Vec::new(),
            timeout_minutes: 5,
            sidebar_hidden: false,
            width: Width::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: Id,
    pub name: String,
    /// Whether its chats are listed in the sidebar.
    #[serde(default)]
    pub expanded: bool,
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
}

impl Message {
    pub fn new(role: Role, content: String) -> Self {
        Message {
            role,
            content,
            model: None,
            tokens_per_second: None,
            note: None,
        }
    }
}

/// Everything about a chat except its messages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chat {
    pub id: Id,
    pub title: String,
    #[serde(default)]
    pub group: Option<Id>,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub tone: Tone,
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
    pub groups: Vec<Group>,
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

    /// `~/.local/share/pista-local-ai`. The app was called Local Chat before, so on the first start
    /// the chats and settings move over from the old folder.
    pub fn default_dir() -> PathBuf {
        let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
        let data = home.join(".local/share");
        move_old_data(&data.join("local-chat"), data.join("pista-local-ai"))
    }

    /// Where Ollama's messages go when the app starts it.
    pub fn ollama_log(&self) -> PathBuf {
        self.dir.join("ollama.log")
    }

    pub fn load(&self) -> Loaded {
        let mut problems = Vec::new();
        let settings = self.read_or_set_aside("settings.json", &mut problems);
        let groups: Vec<Group> = self.read_or_set_aside("groups.json", &mut problems);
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
        // A chat whose group is gone must stay reachable.
        for chat in &mut chats {
            if chat
                .group
                .is_some_and(|id| groups.iter().all(|g| g.id != id))
            {
                chat.group = None;
            }
        }
        chats.sort_by_key(|c| std::cmp::Reverse((c.updated, c.id)));
        Loaded {
            settings,
            groups,
            chats,
            problems,
        }
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        self.write("settings.json", settings)
    }

    pub fn save_groups(&self, groups: &[Group]) -> io::Result<()> {
        self.write("groups.json", &groups)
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

    pub fn delete_chat(&self, id: Id) -> io::Result<()> {
        match fs::remove_file(self.chat_path(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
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
        let path = self.dir.join(name);
        if let Some(parent) = path.parent() {
            create_private_dir(parent)?;
        }
        let temp = path.with_extension("tmp");
        fs::write(&temp, serde_json::to_vec_pretty(value)?)?;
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

/// Chats are personal, so only the user may open the folder.
pub(crate) fn create_private_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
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
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let last = LAST
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |last| {
            Some(millis.max(last + 1))
        })
        .unwrap_or_default();
    millis.max(last + 1)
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

    fn chat(id: Id, updated: u64, group: Option<Id>) -> Chat {
        Chat {
            id,
            title: format!("Chat {id}"),
            group,
            mode: Mode::Education,
            tone: Tone("like a pirate".into()),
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
        let groups = vec![Group {
            id: 7,
            name: "Study".into(),
            expanded: true,
        }];
        let mut reply = Message::new(Role::Assistant, "**Hi**".into());
        reply.tokens_per_second = Some(12.5);
        let messages = vec![Message::new(Role::User, "Hello".into()), reply];
        s.save_settings(&settings).unwrap();
        s.save_groups(&groups).unwrap();
        s.save_chat(&chat(1, 10, Some(7)), &messages).unwrap();
        s.save_chat(&chat(2, 20, None), &[]).unwrap();

        let loaded = s.load();
        assert_eq!(loaded.settings, settings);
        assert_eq!(loaded.groups, groups);
        assert_eq!(loaded.chats, vec![chat(2, 20, None), chat(1, 10, Some(7))]);
        assert_eq!(s.messages(1).unwrap(), messages);
        assert!(loaded.problems.is_empty());

        s.delete_chat(1).unwrap();
        s.delete_chat(1).unwrap();
        assert_eq!(s.load().chats.len(), 1);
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
        assert_eq!(loaded.chats[0].group, None, "its group does not exist");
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
