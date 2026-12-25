//! Tests the client against a tiny fake server that can misbehave on purpose.

use iced::futures::StreamExt;
use pista_local_ai::ollama::{ChatMessage, Client, Event, Model, Problem, PullEvent};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

/// What the fake server does for one request.
enum Reply {
    Json(u16, &'static str),
    /// Sends the parts one by one, then closes the connection or, if `true`, never ends.
    Parts(Vec<&'static [u8]>, bool),
    Silence,
}

type Log = Arc<Mutex<Vec<String>>>;

async fn serve(handler: impl Fn(&str, &str) -> Reply + Send + Sync + 'static) -> (Client, Log) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let log = Log::default();
    let handler = Arc::new(handler);
    let seen = log.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let (handler, seen) = (handler.clone(), seen.clone());
            tokio::spawn(async move {
                let mut data = Vec::new();
                let (head, body) = loop {
                    let mut buffer = [0; 4096];
                    let n = socket.read(&mut buffer).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    data.extend_from_slice(&buffer[..n]);
                    let text = String::from_utf8_lossy(&data).into_owned();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let length = head
                        .to_lowercase()
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok())
                        .unwrap_or(0);
                    if body.len() >= length {
                        break (head.to_owned(), body.to_owned());
                    }
                };
                let path = head.split_whitespace().nth(1).unwrap().to_owned();
                seen.lock().unwrap().push(format!("{path} {body}"));
                let (status, parts, hang) = match handler(&path, &body) {
                    Reply::Json(status, json) => (status, vec![json.as_bytes()], false),
                    Reply::Parts(parts, hang) => (200, parts, hang),
                    Reply::Silence => {
                        tokio::time::sleep(Duration::from_secs(60)).await;
                        return;
                    }
                };
                let head = format!("HTTP/1.1 {status} X\r\nconnection: close\r\n\r\n");
                let _ = socket.write_all(head.as_bytes()).await;
                for part in parts {
                    let _ = socket.write_all(part).await;
                    let _ = socket.flush().await;
                    tokio::time::sleep(Duration::from_millis(40)).await;
                }
                if hang {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                }
            });
        }
    });
    (Client::new(url, Duration::from_millis(400)), log)
}

const LOADED: &str = r#"{"models":[{"name":"m","size":1}]}"#;
const NONE: &str = r#"{"models":[]}"#;

fn model(name: &str) -> Model {
    Model {
        name: name.into(),
        size: 1,
        ..Model::default()
    }
}

async fn chat(client: &Client) -> Vec<Event> {
    let messages = vec![ChatMessage::new("user", "Hi")];
    client
        .chat(model("m"), messages, Some(true), false)
        .collect()
        .await
}

fn text(events: &[Event]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect()
}

fn failure(events: &[Event]) -> Problem {
    match events.last() {
        Some(Event::Failed(f)) => f.problem,
        other => panic!("expected a failure, got {other:?}"),
    }
}

#[tokio::test]
async fn streams_text_even_when_characters_are_split() {
    let (client, log) = serve(|path, _| match path {
        "/api/ps" => Reply::Json(200, NONE),
        "/api/generate" => Reply::Json(200, r#"{"done":true,"done_reason":"load"}"#),
        _ => Reply::Parts(
            vec![
                b"{\"message\":{\"content\":\"\",\"thinking\":\"hm\"}}\n",
                b"{\"message\":{\"content\":\"caf\xc3",
                b"\xa9 \"}}\n{\"message\":{\"content\":\"ok\"}}\n",
                b"{\"message\":{\"content\":\"\"},\"done\":true,\"done_reason\":\"stop\",\"eval_count\":10,\"eval_duration\":2000000000}\n",
            ],
            false,
        ),
    })
    .await;
    let events = chat(&client).await;
    assert_eq!(
        events[..3],
        [Event::Loading, Event::Loaded, Event::Thinking("hm".into())]
    );
    assert_eq!(text(&events), "café ok");
    assert_eq!(
        events.last(),
        Some(&Event::Done {
            tokens_per_second: Some(5.0),
            cut_off: false
        })
    );
    let log = log.lock().unwrap();
    assert!(log[2].starts_with("/api/chat") && log[2].contains("\"content\":\"Hi\""));
    assert!(log[2].contains("\"think\":true") && !log[2].contains("images"));
}

#[tokio::test]
async fn switching_unloads_the_old_model_before_loading_the_new_one() {
    let (client, log) = serve(|path, body| match path {
        "/api/ps" => Reply::Json(200, NONE),
        _ if body.contains("keep_alive") => Reply::Json(200, r#"{"done_reason":"unload"}"#),
        _ => Reply::Json(200, r#"{"done_reason":"load"}"#),
    })
    .await;
    client
        .switch(Some("old".into()), model("m"), false)
        .await
        .unwrap();
    let log = log.lock().unwrap();
    let posts: Vec<_> = log.iter().filter(|l| l.contains("generate")).collect();
    assert_eq!(posts.len(), 2);
    assert!(posts[0].contains("\"keep_alive\":0") && posts[0].contains("\"old\""));
    assert!(posts[1].contains("\"m\"") && !posts[1].contains("keep_alive"));
}

#[tokio::test]
async fn ollama_not_running() {
    let port = TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap();
    let client = Client::new(format!("http://{port}"), Duration::from_secs(1));
    assert_eq!(
        client.models().await.unwrap_err().problem,
        Problem::NotRunning
    );
    assert_eq!(failure(&chat(&client).await), Problem::NotRunning);
}

#[tokio::test]
async fn load_errors_are_explained() {
    for (status, body, expected) in [
        (
            500,
            r#"{"error":"model requires more system memory (9 GiB) than is available (2 GiB)"}"#,
            Problem::NotEnoughRam,
        ),
        (
            404,
            r#"{"error":"model 'm' not found"}"#,
            Problem::ModelMissing,
        ),
        (
            500,
            r#"{"error":"read GGUF metadata: bad"}"#,
            Problem::ModelDamaged,
        ),
        (502, "<html>", Problem::Other),
    ] {
        let (client, _) = serve(move |path, _| match path {
            "/api/ps" => Reply::Json(200, NONE),
            _ => Reply::Json(status, body),
        })
        .await;
        let result = client.switch(None, model("m"), false).await;
        assert_eq!(result.unwrap_err().problem, expected);
        assert_eq!(failure(&chat(&client).await), expected);
    }
}

#[tokio::test]
async fn silence_times_out_while_loading_and_while_replying() {
    let (client, _) = serve(|path, _| match path {
        "/api/ps" => Reply::Json(200, NONE),
        _ => Reply::Silence,
    })
    .await;
    assert_eq!(failure(&chat(&client).await), Problem::TimedOut);

    let (client, _) = serve(|path, _| match path {
        "/api/ps" => Reply::Json(200, LOADED),
        _ => Reply::Parts(vec![b"{\"message\":{\"content\":\"Hel\"}}\n"], true),
    })
    .await;
    let events = chat(&client).await;
    assert_eq!(text(&events), "Hel");
    assert_eq!(failure(&events), Problem::TimedOut);
}

#[tokio::test]
async fn a_broken_reply_keeps_the_text_so_far() {
    for (ending, expected) in [
        (&b""[..], Problem::Other),
        (b"{\"error\":\"signal: killed\"}\n", Problem::NotEnoughRam),
        (b"what?\n", Problem::Other),
    ] {
        let (client, _) = serve(move |path, _| match path {
            "/api/ps" => Reply::Json(200, LOADED),
            _ => Reply::Parts(
                vec![b"{\"message\":{\"content\":\"Hel\"}}\n", ending],
                false,
            ),
        })
        .await;
        let events = chat(&client).await;
        assert_eq!(text(&events), "Hel");
        assert_eq!(failure(&events), expected);
    }
}

#[tokio::test]
async fn another_program_on_the_port() {
    let (client, _) = serve(|_, _| Reply::Json(200, "<html>hello</html>")).await;
    assert_eq!(client.models().await.unwrap_err().problem, Problem::Other);
}

async fn pull(client: &Client) -> Vec<PullEvent> {
    client.pull("m:1b".into()).collect().await
}

#[tokio::test]
async fn a_download_reports_its_progress() {
    let (client, log) = serve(|_, _| {
        Reply::Parts(
            vec![
                b"{\"status\":\"pulling manifest\"}\n",
                b"{\"status\":\"pulling aa\",\"digest\":\"sha256:aa\",\"total\":100}\n",
                b"{\"status\":\"pulling aa\",\"digest\":\"sha256:aa\",\"total\":100,\"completed\":97}\n{\"status\":\"pulling bb\",\"digest\":\"sha256:bb\",\"total\":20,\"completed\":20}\n",
                b"{\"status\":\"verifying sha256 digest\"}\n{\"status\":\"writing manifest\"}\n{\"status\":\"success\"}\n",
            ],
            false,
        )
    })
    .await;
    let events = pull(&client).await;
    let steps: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            PullEvent::Progress { step, done, total } => Some((step.as_str(), *done, *total)),
            _ => None,
        })
        .collect();
    let expected = [
        ("Connecting", 0, 0),
        ("Downloading", 0, 100),
        ("Checking the files", 120, 120),
        ("Finishing", 120, 120),
    ];
    assert_eq!(steps, expected);
    assert_eq!(events.last(), Some(&PullEvent::Done));
    assert!(log.lock().unwrap()[0].contains("\"model\":\"m:1b\""));
}

#[tokio::test]
async fn a_failed_download_says_why() {
    for (part, expected) in [
        (
            &b"{\"error\":\"pull model manifest: file does not exist\"}\n"[..],
            "no model named",
        ),
        (b"{\"status\":\"pulling manifest\"}\n", "internet"),
    ] {
        let (client, _) = serve(move |_, _| Reply::Parts(vec![part], false)).await;
        match pull(&client).await.last() {
            Some(PullEvent::Failed(f)) => assert!(f.help.contains(expected), "{}", f.help),
            other => panic!("expected a failure, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn deleting_a_loaded_model_frees_the_ram_first() {
    let loaded = Arc::new(Mutex::new(true));
    let (client, log) = serve(move |path, _| match path {
        "/api/ps" if *loaded.lock().unwrap() => Reply::Json(200, LOADED),
        "/api/ps" => Reply::Json(200, NONE),
        "/api/generate" => {
            *loaded.lock().unwrap() = false;
            Reply::Json(200, "{}")
        }
        _ => Reply::Json(200, ""),
    })
    .await;
    client.delete("m").await.unwrap();
    let paths: Vec<_> = log
        .lock()
        .unwrap()
        .iter()
        .map(|l| l.split(' ').next().unwrap().to_owned())
        .collect();
    assert_eq!(
        paths,
        ["/api/ps", "/api/generate", "/api/ps", "/api/delete"]
    );

    let (client, _) = serve(|path, _| match path {
        "/api/ps" => Reply::Json(200, NONE),
        _ => Reply::Json(404, r#"{"error":"model 'm' not found"}"#),
    })
    .await;
    client.delete("m").await.unwrap();
}

#[tokio::test]
async fn abilities_come_from_ollama() {
    let (client, _) = serve(|_, body| match body {
        b if b.contains("\"new\"") => Reply::Json(
            200,
            r#"{"capabilities":["completion","vision","thinking"]}"#,
        ),
        b if b.contains("\"old\"") => Reply::Json(200, "{}"),
        _ => Reply::Json(404, r#"{"error":"not found"}"#),
    })
    .await;
    let names = ["new", "old", "gone"].map(str::to_owned).to_vec();
    let all = client.abilities(names).await;
    assert_eq!(all.len(), 1);
    assert!(all["new"].sees && all["new"].thinks);
}

#[tokio::test]
async fn pictures_and_options_are_sent() {
    let (mut client, log) = serve(|path, _| match path {
        "/api/ps" => Reply::Json(200, LOADED),
        _ => Reply::Json(200, "{\"message\":{\"content\":\"A cat\"},\"done\":true}\n"),
    })
    .await;
    client.temperature = Some(0.5);
    client.context = 8192;
    let mut question = ChatMessage::new("user", "What is this?");
    question.images.push("QUJD".into());
    let events: Vec<_> = client
        .chat(model("m"), vec![question], None, false)
        .collect()
        .await;
    assert_eq!(text(&events), "A cat");
    let log = log.lock().unwrap();
    for part in ["\"images\":[\"QUJD\"]", "0.5", "8192"] {
        assert!(log[1].contains(part), "{part} is missing in {}", log[1]);
    }
    assert!(!log[1].contains("think"));
}
