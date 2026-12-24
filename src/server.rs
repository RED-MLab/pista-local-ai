//! Starting `ollama serve` in the background, and stopping it when the app closes.

use crate::{ollama::Failure, prompt::shorten, store};
use std::{
    fs::{self, File},
    io,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// How long Ollama may take to answer after it was started.
const START_LIMIT: Duration = Duration::from_secs(30);
/// How long it may take to stop before it is forced to.
const STOP_LIMIT: Duration = Duration::from_secs(4);

pub const INSTALL_COMMAND: &str = "curl -fsSL https://ollama.com/install.sh | sh";

/// Where Ollama can be when the desktop's PATH doesn't include it.
const PLACES: [&str; 4] = ["/usr/local/bin", "/usr/bin", "/opt/ollama/bin", "/snap/bin"];

/// Finds the `ollama` program.
pub fn find() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin"));
    std::env::split_paths(&path)
        .chain(PLACES.map(PathBuf::from))
        .chain(home)
        .map(|dir| dir.join("ollama"))
        .find(|file| is_program(file))
}

fn is_program(file: &Path) -> bool {
    fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// An `ollama serve` that this app started.
pub struct Server {
    child: Child,
    log: PathBuf,
    pub started: Instant,
    /// Whether it has answered yet.
    pub ready: bool,
}

impl Server {
    /// Starts `program serve`. What it prints goes to the file `log`.
    pub fn start(program: &Path, log: PathBuf) -> io::Result<Self> {
        if let Some(parent) = log.parent() {
            store::create_private_dir(parent)?;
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
        // SAFETY: `prctl` with these arguments only sets a flag of the new process, and it may be
        // called between fork and exec.
        unsafe {
            command.pre_exec(|| {
                // Linux stops Ollama for us if the app crashes or is killed.
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        Ok(Server {
            child: command.spawn()?,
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

    fn signal(&self, signal: libc::c_int) {
        if let Ok(pid) = libc::pid_t::try_from(self.child.id()) {
            // SAFETY: the process was not waited for yet, so the id still belongs to it.
            unsafe { libc::kill(pid, signal) };
        }
    }

    fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Asks Ollama to stop and waits for it. Its models leave the RAM too.
    pub async fn stop(mut self) {
        if self.is_running() {
            self.signal(libc::SIGTERM);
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
        if self.is_running() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn stopped(log: &str) -> Failure {
    if log.contains("address already in use") {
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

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
        Path::new(&format!("/proc/{pid}")).exists()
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
        assert!(is_program(&program) && !is_program(&log));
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
