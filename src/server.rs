//! Starting `ollama serve` in the background, and stopping it when the app closes.

use crate::{
    ollama::Failure,
    prompt::shorten,
    system::{self, Leash},
};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// How long Ollama may take to answer after it was started.
const START_LIMIT: Duration = Duration::from_secs(30);
/// How long it may take to stop before it is forced to.
const STOP_LIMIT: Duration = Duration::from_secs(4);

/// Finds the `ollama` program, also when the PATH doesn't include it.
pub fn find() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(system::ollama_places())
        .map(|dir| {
            dir.join(if cfg!(windows) {
                "ollama.exe"
            } else {
                "ollama"
            })
        })
        .find(|file| system::is_program(file))
}

/// An `ollama serve` that this app started.
pub struct Server {
    child: Child,
    /// Ends Ollama and the programs that it started, if the system needs help with that.
    leash: Option<Leash>,
    log: PathBuf,
    pub started: Instant,
    /// Whether it has answered yet.
    pub ready: bool,
}

impl Server {
    /// Starts `program serve`. What it prints goes to the file `log`.
    pub fn start(program: &Path, log: PathBuf) -> io::Result<Self> {
        if let Some(parent) = log.parent() {
            system::create_private_dir(parent)?;
        }
        let output = File::create(&log)?;
        let mut command = Command::new(program);
        command
            .arg("serve")
            // The app looks for it here, whatever the user's own setting is.
            .env("OLLAMA_HOST", "127.0.0.1:11434")
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output);
        // The app uses one model and one reply at a time, so Ollama doesn't need RAM for more.
        for name in ["OLLAMA_MAX_LOADED_MODELS", "OLLAMA_NUM_PARALLEL"] {
            if std::env::var_os(name).is_none() {
                command.env(name, "1");
            }
        }
        system::prepare(&mut command);
        let child = command.spawn()?;
        Ok(Server {
            leash: Leash::new(&child).ok(),
            child,
            log,
            started: Instant::now(),
            ready: false,
        })
    }

    /// Why Ollama is not answering, or `None` while it is still starting.
    pub fn problem(&mut self) -> Option<Failure> {
        if !matches!(self.child.try_wait(), Ok(None)) {
            let log = fs::read(&self.log).unwrap_or_default();
            return Some(stopped(&String::from_utf8_lossy(&log)));
        }
        (self.started.elapsed() > START_LIMIT).then(|| {
            Failure::other(
                "Ollama is taking long to start",
                "It may still be busy. The app keeps trying and connects when it answers.",
            )
        })
    }

    fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Asks Ollama to stop and waits for it. Its models leave the RAM too.
    pub async fn stop(mut self) {
        if self.is_running() && !system::ask_to_stop(&self.child) {
            return;
        }
        let start = Instant::now();
        while self.is_running() && start.elapsed() < STOP_LIMIT {
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        // `drop` forces it if it is still there.
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Its helpers go first, otherwise nobody would end them.
        self.leash = None;
        if self.is_running() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn stopped(log: &str) -> Failure {
    let lower = log.to_lowercase();
    // Linux says the first, Windows the second.
    if lower.contains("address already in use") || lower.contains("only one usage of each socket") {
        return Failure::other(
            "Ollama could not start",
            "Another program already uses port 11434. Close it, then try again.",
        );
    }
    let last = log.lines().rev().find(|l| !l.trim().is_empty());
    Failure::other(
        "Ollama stopped right after it was started",
        match last {
            Some(line) => format!("It said: {}", shorten(line, 220)),
            None => "It gave no reason. Try: ollama serve".to_owned(),
        },
    )
}

// These use small shell scripts, which Windows doesn't have.
#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;
    use crate::store;

    /// A small script that stands in for Ollama.
    pub(crate) fn fake(script: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("pista-local-ai-server-{}", store::new_id()));
        fs::create_dir_all(&dir).unwrap();
        let program = dir.join("ollama");
        // Written by another process, because Linux refuses to run a file that is still open for
        // writing here, and other tests start programs at the same time.
        let write = "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod +x \"$0\"";
        let done = Command::new("sh")
            .arg("-c")
            .arg(write)
            .arg(&program)
            .arg(script)
            .status();
        assert!(done.unwrap().success());
        (program, dir.join("ollama.log"))
    }

    fn is_alive(pid: u32) -> bool {
        // SAFETY: signal 0 only asks whether the process is there.
        unsafe { libc::kill(pid.cast_signed(), 0) == 0 }
    }

    async fn wait_for_log(log: &Path, text: &str) {
        for _ in 0..200 {
            if fs::read_to_string(log).is_ok_and(|l| l.contains(text)) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the log never had {text:?}");
    }

    #[tokio::test]
    async fn it_runs_until_it_is_stopped() {
        let (program, log) = fake("echo \"$1 $OLLAMA_HOST $OLLAMA_NUM_PARALLEL\"; exec sleep 60");
        assert!(system::is_program(&program) && !system::is_program(&log));
        let mut server = Server::start(&program, log.clone()).unwrap();
        let pid = server.child.id();
        wait_for_log(&log, "serve 127.0.0.1:11434 1").await;
        assert!(server.problem().is_none(), "still starting");
        server.stop().await;
        assert!(!is_alive(pid));
    }

    #[tokio::test]
    async fn dropping_it_stops_it_too() {
        let (program, log) = fake("trap '' TERM; echo up; while :; do sleep 0.1; done");
        let server = Server::start(&program, log.clone()).unwrap();
        let pid = server.child.id();
        wait_for_log(&log, "up").await;
        drop(server);
        assert!(!is_alive(pid));
    }

    #[tokio::test]
    async fn a_crash_is_explained() {
        let (program, log) = fake("echo 'Error: no space left' >&2; exit 1");
        let mut server = Server::start(&program, log).unwrap();
        let _ = server.child.wait();
        assert!(server.problem().unwrap().help.contains("no space left"));
        let busy = stopped("Error: listen tcp 127.0.0.1:11434: bind: address already in use");
        assert!(busy.help.contains("11434"));
    }
}
