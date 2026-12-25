//! A small client for Ollama's REST API, and clear names for what can go wrong.

use crate::{
    catalog::{self, memory_needed},
    system,
};
use iced::futures::{SinkExt, Stream, StreamExt, channel::mpsc};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    fmt,
    future::Future,
    time::{Duration, Instant},
};

pub const DEFAULT_URL: &str = "http://localhost:11434";

/// How long quick requests may take. Loading and replying use the user's own limit.
const QUICK: Duration = Duration::from_secs(10);

/// Tokens that arrive within this time are drawn together, which saves work.
const FRAME: Duration = Duration::from_millis(33);

/// How often the progress of a download is shown.
const PROGRESS: Duration = Duration::from_millis(250);

/// How long a download may be silent. Checking a big file on a slow disk takes a while.
const PULL_SILENCE: Duration = Duration::from_secs(600);

/// A model from `GET /api/tags`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Model {
    pub name: String,
    /// Size on disk in bytes, which is close to what it needs in RAM.
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub details: Details,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Details {
    quantization_level: String,
}

impl Model {
    /// How much it was compressed, for example `Q4_K_M`.
    pub fn quant(&self) -> &str {
        &self.details.quantization_level
    }
}

/// A short name for a model that is easy to read.
pub fn short_name(name: &str) -> String {
    catalog::friendly_name(name).unwrap_or_else(|| {
        // Models from other sites have long names, like hf.co/someone/model:tag.
        crate::prompt::shorten(name.rsplit('/').next().unwrap_or(name), 30)
    })
}

impl fmt::Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}  ·  {}", short_name(&self.name), bytes(self.size))
    }
}

/// `4.7 GB` or `270 MB`
pub fn bytes(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1} GB", n as f64 / 1e9)
    } else {
        format!("{} MB", n / 1_000_000)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    NotRunning,
    NotInstalled,
    /// Ollama is too old for this model.
    NeedsUpdate,
    NotEnoughRam,
    /// Free RAM looks too low, but nothing was tried yet.
    RamWarning,
    ModelMissing,
    ModelDamaged,
    TimedOut,
    Other,
}

/// Something that went wrong, in words for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub problem: Problem,
    pub title: String,
    pub help: String,
    /// A command for the terminal, shown with a copy button.
    pub command: Option<String>,
}

impl Failure {
    fn new(problem: Problem, title: impl Into<String>, help: impl Into<String>) -> Self {
        Failure {
            problem,
            title: title.into(),
            help: help.into(),
            command: None,
        }
    }

    pub fn other(title: impl Into<String>, help: impl Into<String>) -> Self {
        Failure::new(Problem::Other, title, help)
    }

    pub fn not_running() -> Self {
        Failure::new(
            Problem::NotRunning,
            "Ollama is not running",
            "It was closed or has stopped. The app can start it for you.",
        )
    }

    pub fn not_installed() -> Self {
        Failure::new(
            Problem::NotInstalled,
            "Ollama is not installed",
            "It is the free program that runs the models. The app can install it for you.",
        )
    }

    fn timed_out(limit: Duration) -> Self {
        let limit = match limit.as_secs() {
            s if s >= 120 => format!("{} minutes", s / 60),
            60..120 => "1 minute".to_owned(),
            s => format!("{s} seconds"),
        };
        Failure::new(
            Problem::TimedOut,
            "Ollama took too long to answer",
            format!(
                "Nothing arrived for {limit}. The model may be too big for this computer. \
                 Try again, pick a smaller model, or allow more time in Settings."
            ),
        )
    }

    fn stuck() -> Self {
        Failure::new(
            Problem::TimedOut,
            "Ollama is not answering",
            "It is running but may be busy or stuck. Wait a moment and try again, or restart it.",
        )
    }

    fn from_reqwest(error: &reqwest::Error) -> Self {
        if error.is_connect() {
            Failure::not_running()
        } else if error.is_timeout() {
            Failure::stuck()
        } else {
            Failure::other(
                "The connection to Ollama was lost",
                "Ollama may have stopped or crashed. Check that it is running, then try again.",
            )
        }
    }

    /// Turns an error from a download into a clear message.
    fn from_pull(model: &str, text: &str) -> Self {
        let lower = text.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
        let title = format!("{} could not be downloaded", short_name(model));
        if has(&["no space left", "disk quota"]) {
            Failure::other(title, "The disk is full. Free some space, then try again.")
        } else if has(&["newer version of ollama"]) {
            Failure::new(
                Problem::NeedsUpdate,
                title,
                "It needs a newer Ollama. The app can update it for you.",
            )
        } else if has(&["file does not exist", "not found"]) {
            Failure::other(
                title,
                format!("Ollama's library has no model named {model}."),
            )
        } else if has(&["permission denied"]) {
            Failure::other(title, "Ollama may not write to the folder with its models.")
        } else if has(&[
            "dial tcp",
            "no such host",
            "lookup",
            "timeout",
            "connection",
            "network",
            "max retries",
            "forbidden",
            "tls",
            "eof",
        ]) {
            Failure::other(title, "Check your internet connection, then try again.")
        } else {
            Failure::other(title, crate::prompt::shorten(text, 300))
        }
    }

    /// Turns an error text from Ollama into a clear message.
    fn from_ollama(model: &str, status: u16, text: &str) -> Self {
        let lower = text.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
        if has(&[
            "system memory",
            "out of memory",
            "insufficient memory",
            "not enough memory",
            "unable to allocate",
            "failed to allocate",
            "cannot allocate",
            "bad_alloc",
            "signal: killed",
        ]) {
            Failure::new(
                Problem::NotEnoughRam,
                format!("Not enough RAM for {model}"),
                "Close some other apps or pick a smaller model, then try again.",
            )
        } else if has(&["no such file", "try pulling", "manifest"])
            || (status == 404 && lower.contains("not found"))
        {
            Failure::new(
                Problem::ModelMissing,
                format!("The files for {model} are missing"),
                "Delete it on the Models page and install it again.",
            )
        } else if has(&[
            "unknown model architecture",
            "unsupported model architecture",
        ]) {
            Failure::new(
                Problem::NeedsUpdate,
                format!("This version of Ollama can't run {model}"),
                "The app can update it for you. Your models and chats stay.",
            )
        } else if has(&[
            "gguf",
            "exceeds file size",
            "invalid magic",
            "invalid file magic",
            "digest mismatch",
            "unexpected eof",
            "corrupt",
            "error loading model",
            "unable to load model",
            "failed to load model",
        ]) {
            Failure::new(
                Problem::ModelDamaged,
                format!("The file for {model} is damaged"),
                "Delete it on the Models page and install it again.",
            )
        } else if has(&["does not support chat", "does not support generate"]) {
            Failure::other(
                format!("{model} can't chat"),
                "It is made for another job, such as embeddings. Pick another model.",
            )
        } else {
            let text = text.trim();
            Failure::other(
                "Ollama reported a problem",
                if text.is_empty() {
                    format!("It answered with error {status}.")
                } else {
                    crate::prompt::shorten(text, 300)
                },
            )
        }
    }
}

/// What happens while a model is downloaded.
#[derive(Debug, Clone, PartialEq)]
pub enum PullEvent {
    /// How many bytes are done, of how many. Both are 0 when Ollama doesn't say.
    Progress {
        step: String,
        done: u64,
        total: u64,
    },
    Done,
    Failed(Failure),
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PullLine {
    error: Option<String>,
    status: String,
    digest: Option<String>,
    total: u64,
    completed: u64,
}

/// What happens while a reply is made, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The model is not in RAM yet.
    Loading,
    /// The model is in RAM and reads the messages.
    Loaded,
    /// A piece of what the model reasons before it answers.
    Thinking(String),
    Text(String),
    Done {
        tokens_per_second: Option<f64>,
        /// The reply was cut off because the context was full.
        cut_off: bool,
    },
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ChatMessage {
    pub role: &'static str,
    pub content: String,
    /// Pictures as Base64, for models that can see.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
}

impl ChatMessage {
    pub fn new(role: &'static str, content: impl Into<String>) -> Self {
        ChatMessage {
            role,
            content: content.into(),
            images: Vec::new(),
        }
    }
}

/// What a model can do besides writing text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Abilities {
    pub sees: bool,
    pub thinks: bool,
}

#[derive(Deserialize)]
struct Shown {
    /// Older versions of Ollama don't send it.
    capabilities: Option<Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    url: String,
    /// The longest wait for a model to load or for the next piece of a reply.
    pub patience: Duration,
    /// How much text the model can keep in mind, in tokens. The same value is used for loading
    /// and chatting, because Ollama reloads a model when it changes.
    pub context: u32,
    /// Graphics memory that models can use, in bytes.
    pub vram: u64,
    /// How much the model varies its words. Without a number, the model's own setting is used.
    pub temperature: Option<f32>,
}

#[derive(Deserialize)]
struct ErrorBody {
    error: String,
}

#[derive(Deserialize)]
struct Models {
    #[serde(default)]
    models: Vec<Model>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Chunk {
    error: Option<String>,
    message: ChunkMessage,
    done: bool,
    done_reason: Option<String>,
    eval_count: u64,
    eval_duration: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ChunkMessage {
    content: String,
    thinking: Option<String>,
}

impl Client {
    pub fn new(url: impl Into<String>, patience: Duration) -> Self {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            // Never send local traffic through a system proxy.
            .no_proxy()
            .build()
            .unwrap_or_default();
        Client {
            http,
            url: url.into(),
            patience,
            context: 4096,
            vram: 0,
            temperature: None,
        }
    }

    /// The installed models, by name.
    pub async fn models(&self) -> Result<Vec<Model>, Failure> {
        let mut models = self.list("tags").await?;
        models.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(models)
    }

    async fn list(&self, what: &str) -> Result<Vec<Model>, Failure> {
        let request = self.http.get(format!("{}/api/{what}", self.url)).send();
        within(QUICK, async {
            let response = check("", request.await).await?;
            let body: Models = response.json().await.map_err(|_| {
                Failure::other(
                    "Unexpected answer from Ollama",
                    "Another program may be using port 11434.",
                )
            })?;
            Ok(body.models)
        })
        .await
    }

    /// What each of the models can do, as far as Ollama knows.
    pub async fn abilities(&self, models: Vec<String>) -> HashMap<String, Abilities> {
        let mut all = HashMap::new();
        for model in models {
            let request = self.post("show", &json!({ "model": model }));
            let shown = within(QUICK, async {
                let response = check(&model, request.await).await?;
                let shown = response.json::<Shown>().await;
                shown.map_err(|e| Failure::from_reqwest(&e))
            });
            if let Ok(Shown {
                capabilities: Some(list),
            }) = shown.await
            {
                let has = |what: &str| list.iter().any(|c| c == what);
                let abilities = Abilities {
                    sees: has("vision"),
                    thinks: has("thinking"),
                };
                all.insert(model, abilities);
            }
        }
        all
    }

    async fn is_loaded(&self, model: &str) -> Result<bool, Failure> {
        Ok(self.list("ps").await?.iter().any(|m| m.name == model))
    }

    /// Frees the RAM that `model` uses, and waits until it is really gone.
    pub async fn unload(&self, model: &str) -> Result<(), Failure> {
        let body = json!({ "model": model, "keep_alive": 0, "stream": false });
        let request = self.post("generate", &body);
        let result = within(QUICK, async { check(model, request.await).await.map(drop) }).await;
        match result {
            // A model that was deleted can't be unloaded, which is fine.
            Err(f) if f.problem == Problem::ModelMissing => return Ok(()),
            other => other?,
        }
        let start = Instant::now();
        while self.is_loaded(model).await? && start.elapsed() < QUICK {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Ok(())
    }

    /// Unloads `old`, then loads `new`.
    pub async fn switch(
        &self,
        old: Option<String>,
        new: Model,
        ignore_ram: bool,
    ) -> Result<(), Failure> {
        if let Some(old) = old.filter(|old| *old != new.name) {
            self.unload(&old).await?;
        }
        if self.is_loaded(&new.name).await? {
            return Ok(());
        }
        self.load(&new, ignore_ram).await
    }

    async fn load(&self, model: &Model, ignore_ram: bool) -> Result<(), Failure> {
        if !ignore_ram && self.url == DEFAULT_URL {
            let needed = memory_needed(model.size, self.context);
            enough_ram(
                model,
                needed.saturating_sub(self.vram),
                system::ram().map(|r| r.free),
            )?;
        }
        let body = json!({
            "model": model.name,
            "stream": false,
            "options": { "num_ctx": self.context },
        });
        let request = self.post("generate", &body);
        within(self.patience, async {
            let response = check(&model.name, request.await).await?;
            // Read the body too, because it can hold an error as well.
            let text = response
                .text()
                .await
                .map_err(|e| Failure::from_reqwest(&e))?;
            match serde_json::from_str::<ErrorBody>(&text) {
                Ok(body) => Err(Failure::from_ollama(&model.name, 200, &body.error)),
                Err(_) => Ok(()),
            }
        })
        .await
    }

    /// Downloads a model. Dropping the stream stops the download.
    pub fn pull(&self, model: String) -> impl Stream<Item = PullEvent> + use<> {
        let client = self.clone();
        iced::stream::channel(16, async move |mut out: mpsc::Sender<PullEvent>| {
            let last = match client.read_pull(&model, &mut out).await {
                Ok(()) => PullEvent::Done,
                Err(failure) => PullEvent::Failed(failure),
            };
            let _ = out.send(last).await;
        })
    }

    async fn read_pull(
        &self,
        model: &str,
        out: &mut mpsc::Sender<PullEvent>,
    ) -> Result<(), Failure> {
        let request = self.post("pull", &json!({ "model": model, "stream": true }));
        let response = tokio::time::timeout(PULL_SILENCE, request)
            .await
            .map_err(|_| Failure::stuck())?
            .map_err(|e| Failure::from_reqwest(&e))?;
        let mut body = response.bytes_stream();
        let mut lines = Vec::new();
        // A model has several parts, and each one reports its own progress.
        let mut parts: HashMap<String, (u64, u64)> = HashMap::new();
        let mut last_sent: Option<(Instant, &str)> = None;
        loop {
            let part = tokio::time::timeout(PULL_SILENCE, body.next())
                .await
                .map_err(|_| Failure::stuck())?
                .ok_or_else(|| Failure::from_pull(model, "connection closed"))?
                .map_err(|e| Failure::from_reqwest(&e))?;
            lines.extend_from_slice(&part);
            while let Some(end) = lines.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = lines.drain(..=end).collect();
                if line.trim_ascii().is_empty() {
                    continue;
                }
                let line: PullLine = serde_json::from_slice(&line)
                    .map_err(|_| Failure::from_pull(model, "Ollama gave an unexpected answer."))?;
                if let Some(error) = line.error {
                    return Err(Failure::from_pull(model, &error));
                }
                let step = match line.status.as_str() {
                    "success" => return Ok(()),
                    "pulling manifest" => "Connecting",
                    s if s.starts_with("pulling") => "Downloading",
                    s if s.starts_with("verifying") => "Checking the files",
                    _ => "Finishing",
                };
                if let Some(digest) = line.digest {
                    // Parts come one after the other, and the last bytes of one are not reported.
                    if !parts.contains_key(&digest) {
                        parts.values_mut().for_each(|(done, total)| *done = *total);
                    }
                    parts.insert(digest, (line.completed, line.total));
                }
                if last_sent.is_some_and(|(t, s)| s == step && t.elapsed() < PROGRESS) {
                    continue;
                }
                last_sent = Some((Instant::now(), step));
                let _ = out
                    .send(PullEvent::Progress {
                        step: step.to_owned(),
                        done: parts.values().map(|(done, _)| done).sum(),
                        total: parts.values().map(|(_, total)| total).sum(),
                    })
                    .await;
            }
        }
    }

    /// Deletes a model from the disk, and from RAM if it is loaded.
    pub async fn delete(&self, model: &str) -> Result<(), Failure> {
        if self.is_loaded(model).await? {
            self.unload(model).await?;
        }
        let request = self
            .http
            .delete(format!("{}/api/delete", self.url))
            .json(&json!({ "model": model }))
            .send();
        match within(QUICK, async { check(model, request.await).await.map(drop) }).await {
            // It is gone already, which is what the user wants.
            Err(f) if f.problem == Problem::ModelMissing => Ok(()),
            other => other,
        }
    }

    /// Asks for a reply. Dropping the stream stops the model. `think` is only for models that can
    /// do it.
    pub fn chat(
        &self,
        model: Model,
        messages: Vec<ChatMessage>,
        think: Option<bool>,
        ignore_ram: bool,
    ) -> impl Stream<Item = Event> + use<> {
        let client = self.clone();
        iced::stream::channel(64, async move |mut out: mpsc::Sender<Event>| {
            let result = client
                .reply(model, messages, think, ignore_ram, &mut out)
                .await;
            let last = result.unwrap_or_else(Event::Failed);
            let _ = out.send(last).await;
        })
    }

    async fn reply(
        &self,
        model: Model,
        messages: Vec<ChatMessage>,
        think: Option<bool>,
        ignore_ram: bool,
        out: &mut mpsc::Sender<Event>,
    ) -> Result<Event, Failure> {
        if !self.is_loaded(&model.name).await? {
            let _ = out.send(Event::Loading).await;
            self.load(&model, ignore_ram).await?;
        }
        let _ = out.send(Event::Loaded).await;

        let mut body = json!({
            "model": model.name,
            "messages": messages,
            "stream": true,
            "options": { "num_ctx": self.context },
        });
        if let Some(temperature) = self.temperature {
            body["options"]["temperature"] = json!(temperature);
        }
        match think {
            // These can't stop thinking, only do it less.
            Some(false) if model.name.starts_with("gpt-oss") => body["think"] = json!("low"),
            Some(think) => body["think"] = json!(think),
            None => {}
        }
        let request = self.post("chat", &body);
        let response = within(self.patience, async {
            check(&model.name, request.await).await
        })
        .await?;

        let mut text = String::new();
        let result = self.read_reply(&model.name, response, &mut text, out).await;
        // Whatever arrived before a problem is still shown.
        if !text.is_empty() {
            let _ = out.send(Event::Text(text)).await;
        }
        result
    }

    /// Sends the text as it arrives. What was not sent yet is left in `text`.
    async fn read_reply(
        &self,
        model: &str,
        response: reqwest::Response,
        text: &mut String,
        out: &mut mpsc::Sender<Event>,
    ) -> Result<Event, Failure> {
        let mut body = response.bytes_stream();
        let mut lines = Vec::new();
        let mut last_sent = Instant::now();
        let mut thoughts = String::new();
        loop {
            let part = tokio::time::timeout(self.patience, body.next())
                .await
                .map_err(|_| Failure::timed_out(self.patience))?
                .ok_or_else(|| {
                    Failure::other(
                        "The reply was cut short",
                        "Ollama closed the connection before the reply was finished.",
                    )
                })?
                .map_err(|e| Failure::from_reqwest(&e))?;
            lines.extend_from_slice(&part);
            while let Some(end) = lines.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = lines.drain(..=end).collect();
                if line.trim_ascii().is_empty() {
                    continue;
                }
                let chunk: Chunk = serde_json::from_slice(&line).map_err(|_| {
                    Failure::other(
                        "Unexpected answer from Ollama",
                        "Part of the reply could not be read. Try again.",
                    )
                })?;
                if let Some(error) = chunk.error {
                    return Err(Failure::from_ollama(model, 200, &error));
                }
                thoughts.push_str(&chunk.message.thinking.unwrap_or_default());
                let answers = !chunk.message.content.is_empty() || chunk.done;
                if !thoughts.is_empty() && (answers || last_sent.elapsed() >= FRAME) {
                    last_sent = Instant::now();
                    let _ = out
                        .send(Event::Thinking(std::mem::take(&mut thoughts)))
                        .await;
                }
                text.push_str(&chunk.message.content);
                if !text.is_empty() && (chunk.done || last_sent.elapsed() >= FRAME) {
                    last_sent = Instant::now();
                    let _ = out.send(Event::Text(std::mem::take(text))).await;
                }
                if chunk.done {
                    let seconds = chunk.eval_duration as f64 / 1e9;
                    return Ok(Event::Done {
                        tokens_per_second: (seconds > 0.0)
                            .then_some(chunk.eval_count as f64 / seconds),
                        cut_off: chunk.done_reason.as_deref() == Some("length"),
                    });
                }
            }
        }
    }

    fn post(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> impl Future<Output = reqwest::Result<reqwest::Response>> + use<> {
        self.http
            .post(format!("{}/api/{path}", self.url))
            .json(body)
            .send()
    }
}

async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, Failure>>,
) -> Result<T, Failure> {
    tokio::time::timeout(limit, work).await.unwrap_or_else(|_| {
        Err(if limit == QUICK {
            Failure::stuck()
        } else {
            Failure::timed_out(limit)
        })
    })
}

/// Passes good responses through and explains the others.
async fn check(
    model: &str,
    response: reqwest::Result<reqwest::Response>,
) -> Result<reqwest::Response, Failure> {
    let response = response.map_err(|e| Failure::from_reqwest(&e))?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let text = response.text().await.unwrap_or_default();
    let text = serde_json::from_str::<ErrorBody>(&text).map_or(text, |b| b.error);
    Err(Failure::from_ollama(model, status.as_u16(), &text))
}

/// Warns before a model that clearly doesn't fit makes the whole computer freeze.
fn enough_ram(model: &Model, needed: u64, free: Option<u64>) -> Result<(), Failure> {
    match free {
        Some(free) if free < needed => Err(Failure::new(
            Problem::RamWarning,
            format!("Not enough free RAM for {}", model.name),
            format!(
                "It needs about {} but only {} is free. Close some other apps or pick a smaller \
                 model. Loading it anyway can make the computer very slow.",
                bytes(needed),
                bytes(free)
            ),
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(status: u16, text: &str) -> Problem {
        Failure::from_ollama("m", status, text).problem
    }

    /// These texts were copied from real Ollama versions.
    #[test]
    fn real_errors_are_recognised() {
        assert_eq!(
            problem(
                500,
                "model requires more system memory (5.6 GiB) than is available (2.1 GiB)"
            ),
            Problem::NotEnoughRam
        );
        assert_eq!(
            problem(500, "llama runner process has terminated: signal: killed"),
            Problem::NotEnoughRam
        );
        assert_eq!(
            problem(
                500,
                "llama-server process has terminated: exit status 1: ggml_aligned_malloc: \
                 insufficient memory (attempted to allocate 768.00 MB)"
            ),
            Problem::NotEnoughRam
        );
        assert_eq!(
            problem(404, "model \"m\" not found, try pulling it first"),
            Problem::ModelMissing
        );
        assert_eq!(problem(404, "model 'm' not found"), Problem::ModelMissing);
        assert_eq!(
            problem(
                500,
                "read GGUF metadata \"/x\": unsupported file type [113 72 145 48]"
            ),
            Problem::ModelDamaged
        );
        assert_eq!(
            problem(
                500,
                "read GGUF metadata \"/x\": unsupported tensor \"blk.3\" offset+size exceeds file size"
            ),
            Problem::ModelDamaged
        );
        assert_eq!(problem(500, "something new"), Problem::Other);
    }

    #[test]
    fn download_errors_are_explained() {
        let help = |text| Failure::from_pull("llama3.2:3b", text).help;
        // The first four texts were copied from Ollama.
        assert!(help("pull model manifest: file does not exist").contains("no model named"));
        assert!(
            help("pull model manifest: Get \"https://registry.ollama.ai/v2/\": dial tcp: lookup registry.ollama.ai: no such host")
                .contains("internet")
        );
        assert!(help("write /x/blobs/sha256-1-partial: no space left on device").contains("full"));
        assert!(
            help("pull model manifest: 412: this model requires a newer version of Ollama")
                .contains("newer Ollama")
        );
        assert_eq!(help("something new"), "something new");
    }

    #[test]
    fn long_model_names_are_shortened() {
        let name = "hf.co/someone/Llama-3.2-3B-Instruct-GGUF:Q4_K_M".to_owned();
        let shown = Model {
            name,
            size: 2_020_000_000,
            ..Model::default()
        }
        .to_string();
        assert_eq!(shown, "Llama-3.2-3B-Instruct-GGUF:Q4…  ·  2.0 GB");
    }

    #[test]
    fn ram_check_warns_only_when_needed() {
        let model = Model {
            name: "big".into(),
            size: 4_700_000_000,
            ..Model::default()
        };
        let needed = memory_needed(model.size, 4096);
        let warning = enough_ram(&model, needed, Some(3_000_000_000)).unwrap_err();
        assert_eq!(warning.problem, Problem::RamWarning);
        assert!(warning.help.contains("5.5 GB") && warning.help.contains("3.0 GB"));
        assert!(enough_ram(&model, needed, Some(6_000_000_000)).is_ok());
        assert!(enough_ram(&model, needed, None).is_ok());
    }
}
