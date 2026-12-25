//! Installing and deleting models from the Models screen.

use crate::{
    app::{App, Message},
    catalog,
    chat::{Notice, Retry},
    ollama::{Failure, PullEvent},
    setup::{self, Setup},
};
use iced::{Task, task::Handle};
use std::time::{Duration, Instant};

/// How often the speed is worked out again.
const SPEED_TIME: Duration = Duration::from_secs(2);

/// How long a newly installed Ollama gets before the app looks for it.
const SETTLE: Duration = Duration::from_secs(3);

/// A model that is being downloaded.
pub struct Download {
    pub number: u64,
    /// The full name for Ollama.
    pub tag: String,
    pub step: String,
    pub done: u64,
    /// The size from the list, until Ollama says exactly.
    pub total: u64,
    /// Bytes per second, once it is known.
    pub speed: Option<u64>,
    /// When the speed was worked out, and how much was done then.
    measured: Option<(Instant, u64)>,
    /// Stops the download when it is dropped.
    _handle: Handle,
}

impl Download {
    /// From 0 to 1.
    pub fn progress(&self) -> f32 {
        if self.total == 0 {
            return 0.0;
        }
        (self.done as f64 / self.total as f64).min(1.0) as f32
    }

    pub fn percent(&self) -> String {
        format!("{:.0}%", (self.progress() * 100.0).floor())
    }

    /// `about 5 min left`, once the speed is known.
    pub fn time_left(&self) -> Option<String> {
        let speed = self.speed.filter(|s| *s > 0)?;
        Some(match self.total.saturating_sub(self.done) / speed {
            s if s < 60 => "less than a minute left".to_owned(),
            s if s < 5400 => format!("about {} min left", s.div_ceil(60)),
            s => format!("about {} hours left", s.div_ceil(3600)),
        })
    }

    fn update(&mut self, step: String, done: u64, total: u64) {
        self.step = step;
        if total == 0 {
            return;
        }
        // The first, tiny part says little about the whole size.
        self.total = self.total.max(total);
        self.done = done;
        match self.measured {
            None => self.measured = Some((Instant::now(), done)),
            Some((time, before)) if time.elapsed() >= SPEED_TIME => {
                let speed = done.saturating_sub(before) as f64 / time.elapsed().as_secs_f64();
                self.speed = Some(speed as u64);
                self.measured = Some((Instant::now(), done));
            }
            Some(_) => {}
        }
    }
}

impl App {
    pub(crate) fn download(&self, tag: &str) -> Option<&Download> {
        self.downloads.iter().find(|d| d.tag == tag)
    }

    pub(crate) fn install(&mut self, tag: String) -> Task<Message> {
        if self.download(&tag).is_some() {
            return Task::none();
        }
        self.notice = None;
        let number = self.next_job();
        let (task, handle) = Task::run(self.client.pull(tag.clone()), move |event| Message::Pull {
            number,
            event,
        })
        .abortable();
        self.downloads.push(Download {
            number,
            step: "Connecting".to_owned(),
            done: 0,
            total: catalog::find(&tag).map_or(0, catalog::Choice::bytes),
            speed: None,
            measured: None,
            tag,
            _handle: handle.abort_on_drop(),
        });
        task
    }

    pub(crate) fn pulled(&mut self, number: u64, event: PullEvent) -> Task<Message> {
        let Some(index) = self.downloads.iter().position(|d| d.number == number) else {
            return Task::none();
        };
        match event {
            PullEvent::Progress { step, done, total } => {
                self.downloads[index].update(step, done, total);
            }
            PullEvent::Done => {
                self.downloads.remove(index);
                return self.find_models();
            }
            PullEvent::Failed(failure) => {
                let download = self.downloads.remove(index);
                self.fail(failure, Retry::Install(download.tag));
            }
        }
        Task::none()
    }

    /// Installs Ollama, or a newer version of it, with its own installer.
    pub(crate) fn install_ollama(&mut self) -> Task<Message> {
        if self.setup.is_some() {
            return Task::none();
        }
        self.notice = None;
        self.stop();
        // An old version that this app started must not be in the way.
        self.server = None;
        self.setup = Some(Setup::new());
        Task::run(setup::install(), Message::Setup)
    }

    pub(crate) fn setup_event(&mut self, event: setup::Event) -> Task<Message> {
        match event {
            setup::Event::Progress(step, progress) => {
                if let Some(setup) = &mut self.setup {
                    setup.update(step, progress);
                }
                Task::none()
            }
            setup::Event::Done => {
                if let Some(setup) = &mut self.setup {
                    setup.update(Some("Connecting to Ollama".to_owned()), None);
                }
                // The installer starts Ollama itself, which takes a moment.
                let wait = async { tokio::time::sleep(SETTLE).await };
                Task::perform(wait, |()| Message::SetupSettled)
            }
            setup::Event::Failed(failure) => {
                self.setup = None;
                self.notice = Some(Notice {
                    failure,
                    retry: Some(Retry::Models),
                });
                Task::none()
            }
        }
    }

    /// Looks for the new Ollama, and starts it if its installer didn't.
    pub(crate) fn setup_settled(&mut self) -> Task<Message> {
        self.setup = None;
        self.may_start = true;
        self.find_models()
    }

    /// Dropping the download closes the connection, which makes Ollama stop too.
    pub(crate) fn cancel_download(&mut self, number: u64) {
        self.downloads.retain(|d| d.number != number);
    }

    pub(crate) fn delete_model(&mut self, name: String) -> Task<Message> {
        self.dialog = None;
        if self.is_busy_with(&name) {
            return Task::none();
        }
        let client = self.client.clone();
        Task::perform(
            async move { client.delete(&name).await },
            Message::ModelDeleted,
        )
    }

    pub(crate) fn model_deleted(&mut self, result: Result<(), Failure>) -> Task<Message> {
        if let Err(failure) = result {
            self.fail(failure, Retry::Models);
        }
        self.find_models()
    }

    /// Whether the model is loading or writing right now, so that it can't be deleted.
    pub(crate) fn is_busy_with(&self, model: &str) -> bool {
        self.job.as_ref().is_some_and(|j| j.model.name == model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_and_speed() {
        let (_, handle) = Task::<()>::none().abortable();
        let mut download = Download {
            number: 1,
            tag: "x".into(),
            step: String::new(),
            done: 0,
            total: 2_000,
            speed: None,
            measured: None,
            _handle: handle,
        };
        download.update("Downloading".into(), 10, 100);
        assert_eq!(
            download.total, 2_000,
            "the first part is not the whole model"
        );
        download.update("Downloading".into(), 1_010, 2_010);
        assert_eq!(download.percent(), "50%");
        download.measured = Some((Instant::now() - Duration::from_secs(4), 10));
        download.update("Downloading".into(), 2_010, 2_010);
        assert!((490..=500).contains(&download.speed.unwrap()));
        assert_eq!(download.percent(), "100%");
        assert_eq!(download.time_left().unwrap(), "less than a minute left");
        download.total = 502_010;
        assert_eq!(download.time_left().unwrap(), "about 17 min left");
        download.total = 2_010;
        download.update("Checking the files".into(), 0, 0);
        assert_eq!(
            download.percent(),
            "100%",
            "steps without numbers keep the bar"
        );
    }
}
