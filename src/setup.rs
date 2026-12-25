//! Installing or updating Ollama with its official installer, so that nobody needs a terminal.

use crate::{ollama::Failure, prompt::shorten, system};
use iced::futures::{Stream, StreamExt, channel::mpsc, stream};
use std::{
    io::{self, Read},
    process::{Command, Stdio},
};

/// What Linux runs as administrator. It gets the tools that Ollama's installer needs, then runs
/// that installer.
const LINUX: &str = r#"
exec 2>&1
set -e
export PATH="/usr/local/sbin:/usr/local/bin:$PATH"
missing=""
for tool in curl zstd; do
    command -v "$tool" >/dev/null || missing="$missing $tool"
done
if [ -n "$missing" ]; then
    echo ">>> Installing$missing"
    if command -v apt-get >/dev/null; then
        apt-get update || true
        DEBIAN_FRONTEND=noninteractive apt-get install -y $missing
    elif command -v dnf >/dev/null; then
        dnf install -y $missing
    elif command -v pacman >/dev/null; then
        pacman -S --noconfirm --needed $missing
    elif command -v zypper >/dev/null; then
        zypper --non-interactive install $missing
    else
        echo "Please install$missing first."
        exit 1
    fi
fi
script="$(mktemp)"
trap 'rm -f "$script"' EXIT
curl -fsSL https://ollama.com/install.sh -o "$script"
sh "$script"
"#;

/// Ollama's own installer script for Windows. It checks the signature of what it downloads.
const WINDOWS: &str = "$ErrorActionPreference = 'Stop'; \
     [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
     Invoke-RestMethod https://ollama.com/install.ps1 | Invoke-Expression";

/// What a Mac runs. Ollama's script for the terminal would ask for a password there, only to add the
/// `ollama` command, which this app doesn't need. So this gets the same download without it, and
/// checks that it was signed by the makers of Ollama.
const MAC: &str = r#"
exec 2>&1
set -e
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
echo ">>> Downloading Ollama"
curl -fL --progress-bar -o "$dir/ollama.zip" https://ollama.com/download/Ollama-darwin.zip
echo ">>> Installing Ollama"
ditto -xk "$dir/ollama.zip" "$dir/new"
codesign --verify --deep --strict \
    -R '=anchor apple generic and certificate leaf[subject.OU] = "3MU9H2V9Y9"' "$dir/new/Ollama.app"
place=/Applications
if [ ! -w "$place" ]; then
    place="$HOME/Applications"
    mkdir -p "$place"
fi
running=""
if pgrep -x Ollama >/dev/null; then
    running=yes
    pkill -x Ollama || true
    sleep 2
fi
# The old version comes back if the new one can't take its place.
if [ -e "$place/Ollama.app" ]; then
    mv "$place/Ollama.app" "$dir/old.app"
fi
if ! mv "$dir/new/Ollama.app" "$place/"; then
    [ ! -e "$dir/old.app" ] || mv "$dir/old.app" "$place/Ollama.app"
    exit 1
fi
if [ -n "$running" ]; then
    open "$place/Ollama.app" --args hidden
fi
"#;

/// The same for people who want to do it by hand.
pub const BY_HAND: &str = if cfg!(windows) {
    "irm https://ollama.com/install.ps1 | iex"
} else {
    "curl -fsSL https://ollama.com/install.sh | sh"
};

pub const DOWNLOAD_PAGE: &str = "https://ollama.com/download";

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// What it does now, and how far a download is, from 0 to 1.
    Progress(Option<String>, Option<f32>),
    Done,
    Failed(Failure),
}

/// The installation as it is shown on the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub step: String,
    pub progress: Option<f32>,
}

impl Setup {
    pub fn new() -> Self {
        Setup {
            step: if cfg!(any(windows, target_os = "macos")) {
                "Preparing".to_owned()
            } else {
                "Waiting for your password".to_owned()
            },
            progress: None,
        }
    }

    pub fn update(&mut self, step: Option<String>, progress: Option<f32>) {
        if let Some(step) = step {
            self.step = step;
            self.progress = None;
        }
        if progress.is_some() {
            self.progress = progress;
        }
    }
}

impl Default for Setup {
    fn default() -> Self {
        Self::new()
    }
}

fn command() -> Command {
    let mut command;
    if cfg!(windows) {
        command = Command::new("powershell.exe");
        command.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            WINDOWS,
        ]);
    } else if cfg!(target_os = "macos") {
        command = Command::new("/bin/sh");
        command.args(["-c", MAC]);
    } else {
        // Shows the system's own window for the password. The app never sees it.
        command = Command::new(if system::is_admin() { "env" } else { "pkexec" });
        command.args(["/bin/sh", "-c", LINUX]);
    }
    command
}

/// Runs the installer. It goes on even if the stream is dropped, because half an installation
/// would be worse.
pub fn install() -> impl Stream<Item = Event> {
    run(command())
}

/// Nothing happens before somebody listens to the stream.
fn run(mut command: Command) -> impl Stream<Item = Event> {
    stream::once(async move {
        let (sender, receiver) = mpsc::unbounded();
        std::thread::spawn(move || {
            let result = follow(&mut command, |event| {
                let _ = sender.unbounded_send(event);
            });
            let _ = sender.unbounded_send(match result {
                Ok(()) => Event::Done,
                Err(failure) => Event::Failed(failure),
            });
        });
        receiver
    })
    .flatten()
}

fn follow(command: &mut Command, mut send: impl FnMut(Event)) -> Result<(), Failure> {
    system::hide_window(command);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| by_hand(&e.to_string()))?;
    // Errors are read by another thread, so that neither side has to wait for the other.
    let mut errors = child.stderr.take();
    let errors = std::thread::spawn(move || {
        let mut text = Vec::new();
        if let Some(errors) = &mut errors {
            let _ = errors.read_to_end(&mut text);
        }
        String::from_utf8_lossy(&text).into_owned()
    });
    let mut log = String::new();
    if let Some(output) = child.stdout.take() {
        let _ = read_lines(output, |line| {
            let (step, progress) = understand(line);
            if progress.is_none() {
                log.push_str(line);
                log.push('\n');
            }
            if step.is_some() || progress.is_some() {
                send(Event::Progress(step, progress));
            }
        });
    }
    let status = child.wait().map_err(|e| by_hand(&e.to_string()))?;
    log.push_str(&errors.join().unwrap_or_default());
    if status.success() {
        Ok(())
    } else {
        Err(explain(status.code(), &log))
    }
}

/// Progress bars end their lines with a carriage return, so both kinds of line ends count.
fn read_lines(mut output: impl Read, mut each: impl FnMut(&str)) -> io::Result<()> {
    let mut line = Vec::new();
    let mut buffer = [0; 1024];
    loop {
        let n = output.read(&mut buffer)?;
        for byte in &buffer[..n] {
            if matches!(byte, b'\n' | b'\r') {
                each(String::from_utf8_lossy(&line).trim());
                line.clear();
            } else {
                line.push(*byte);
            }
        }
        if n == 0 {
            each(String::from_utf8_lossy(&line).trim());
            return Ok(());
        }
    }
}

/// Turns a line of the installer into a step for the user or into progress.
fn understand(line: &str) -> (Option<String>, Option<f32>) {
    let percent = line
        .split_whitespace()
        .next_back()
        .and_then(|word| word.strip_suffix('%'))
        .and_then(|number| number.parse::<f32>().ok());
    if let Some(percent) = percent {
        return (None, Some((percent / 100.0).clamp(0.0, 1.0)));
    }
    let Some(step) = line.strip_prefix(">>>") else {
        return (None, None);
    };
    let lower = step.to_lowercase();
    let step = if lower.contains("downloading") {
        "Downloading Ollama"
    } else if lower.contains("curl") || lower.contains("zstd") {
        "Installing helper tools"
    } else if lower.contains("installing") {
        "Installing Ollama"
    } else {
        "Setting up Ollama"
    };
    (Some(step.to_owned()), None)
}

/// The app can't do it here, so it shows how to do it.
fn by_hand(reason: &str) -> Failure {
    let mut failure = Failure::not_installed();
    failure.title = "Ollama could not be installed from here".into();
    failure.help = format!(
        "{} Open {}, run this command, then come back:",
        shorten(reason, 160).trim_end_matches('.').to_owned() + ".",
        if cfg!(windows) {
            "PowerShell"
        } else {
            "a terminal"
        }
    );
    failure.command = Some(BY_HAND.to_owned());
    failure
}

fn explain(code: Option<i32>, log: &str) -> Failure {
    let lower = log.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if !cfg!(windows) && code == Some(126) {
        let mut failure = Failure::not_installed();
        failure.title = "The installation was cancelled".into();
        failure.help = "It needs your password to install Ollama. You can try again.".into();
        return failure;
    }
    if has(&[
        "could not resolve",
        "couldn't resolve",
        "failed to connect",
        "remote name could not be resolved",
        "timed out",
        "unable to connect",
        "download failed",
    ]) {
        let mut failure = Failure::not_installed();
        failure.title = "Ollama could not be downloaded".into();
        failure.help = "Check your internet connection, then try again.".into();
        return failure;
    }
    if has(&["no space left", "not enough space"]) {
        let mut failure = Failure::not_installed();
        failure.title = "The disk is full".into();
        failure.help = "Ollama needs at least 4 GB. Free some space, then try again.".into();
        return failure;
    }
    let last = log.lines().rev().find(|l| !l.trim().is_empty());
    by_hand(last.unwrap_or("The installer stopped without a reason"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ollama::Problem;

    #[test]
    fn lines_of_the_installer_are_understood() {
        // Copied from Ollama's scripts.
        let step = |line| understand(line).0;
        assert_eq!(
            step(">>> Downloading Ollama for Windows...").as_deref(),
            Some("Downloading Ollama")
        );
        assert_eq!(
            step(">>> Downloading ollama-linux-amd64.tar.zst").as_deref(),
            Some("Downloading Ollama")
        );
        assert_eq!(
            step(">>> Creating ollama systemd service...").as_deref(),
            Some("Setting up Ollama")
        );
        assert_eq!(step("Reading package lists..."), None);
        assert_eq!(understand("########      45.5%"), (None, Some(0.455)));
        assert_eq!(understand(""), (None, None));
    }

    #[test]
    fn progress_bars_are_read_piece_by_piece() {
        let mut lines = Vec::new();
        let text = b">>> A\n###  10.0%\r#### 20.0%\r\nend";
        read_lines(&text[..], |l| lines.push(l.to_owned())).unwrap();
        assert_eq!(lines, [">>> A", "###  10.0%", "#### 20.0%", "", "end"]);
    }

    #[test]
    fn problems_are_explained() {
        let internet = explain(Some(6), "curl: (6) Could not resolve host: ollama.com");
        assert!(internet.help.contains("internet") && internet.command.is_none());
        assert_eq!(
            internet.problem,
            Problem::NotInstalled,
            "it can be tried again"
        );
        let other = explain(Some(1), "x\nERROR: Unsupported architecture: riscv\n\n");
        assert!(other.help.contains("riscv"));
        assert_eq!(other.command.as_deref(), Some(BY_HAND));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_whole_installation() {
        let script = |text: &str| {
            let mut command = Command::new("sh");
            command.args(["-c", text]);
            run(command).collect::<Vec<_>>()
        };
        let good = script("echo '>>> Downloading x'; printf '# 50.0%%\\r'; echo note >&2").await;
        assert_eq!(
            good,
            [
                Event::Progress(Some("Downloading Ollama".into()), None),
                Event::Progress(None, Some(0.5)),
                Event::Done
            ]
        );
        let bad = script("echo 'no space left on device' >&2; exit 1").await;
        assert!(matches!(&bad[..], [Event::Failed(f)] if f.title.contains("full")));
        let cancelled = script("exit 126").await;
        assert!(matches!(&cancelled[..], [Event::Failed(f)] if f.title.contains("cancelled")));

        // Just making the stream must not start anything.
        let mark = std::env::temp_dir().join(format!("pista-setup-{}", crate::store::new_id()));
        let mut command = Command::new("touch");
        command.arg(&mark);
        drop(run(command));
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert!(!mark.exists());

        let missing = run(Command::new("/no/such/program"))
            .collect::<Vec<_>>()
            .await;
        assert!(matches!(&missing[..], [Event::Failed(f)] if f.command.is_some()));
    }
}
