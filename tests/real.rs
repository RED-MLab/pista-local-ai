//! Installs the real Ollama the way the app does it, downloads a tiny model and talks to it.
//!
//! This changes the computer and needs the internet, so it only runs when it is asked for:
//! `cargo test --test real -- --ignored --nocapture`

use iced::futures::StreamExt;
use pista_local_ai::{
    ollama::{ChatMessage, Client, DEFAULT_URL, Event, PullEvent},
    server::{self, Server},
    setup,
    system::Computer,
};
use std::time::Duration;

const MODEL: &str = "qwen3:0.6b";

#[tokio::test]
#[ignore = "installs Ollama on this computer"]
async fn from_nothing_to_an_answer() {
    println!("{:?}", Computer::look());
    if server::find().is_none() {
        let mut last = None;
        let mut steps = Box::pin(setup::install());
        while let Some(event) = steps.next().await {
            if !matches!(&event, setup::Event::Progress(None, _)) {
                println!("{event:?}");
            }
            last = Some(event);
        }
        assert_eq!(last, Some(setup::Event::Done));
    }
    let program = server::find().expect("Ollama is not where the app looks for it");
    println!("Found {}", program.display());

    let client = Client::new(DEFAULT_URL, Duration::from_secs(300));
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut started = None;
    if client.models().await.is_err() {
        let log = std::env::temp_dir().join("pista-real/ollama.log");
        started = Some(Server::start(&program, log).unwrap());
    }
    let mut models = client.models().await;
    for _ in 0..60 {
        if models.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        models = client.models().await;
    }
    println!(
        "Started by this test: {}. Models: {models:?}",
        started.is_some()
    );
    models.unwrap();

    let events: Vec<_> = client.pull(MODEL.to_owned()).collect().await;
    assert_eq!(events.last(), Some(&PullEvent::Done), "{events:?}");
    let models = client.models().await.unwrap();
    let model = models.into_iter().find(|m| m.name == MODEL).unwrap();
    let abilities = client.abilities(vec![MODEL.to_owned()]).await;
    println!("{abilities:?}");
    assert!(abilities[MODEL].thinks && !abilities[MODEL].sees);
    let question = ChatMessage::new(
        "user",
        "What is the capital of France? Answer with one word.",
    );
    let events: Vec<_> = client
        .chat(model, vec![question], Some(false), true)
        .collect()
        .await;
    let answer: String = events
        .iter()
        .filter_map(|e| match e {
            Event::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    println!("Answer: {answer}");
    assert!(answer.contains("Paris"), "{events:?}");
    client.delete(MODEL).await.unwrap();

    if let Some(server) = started {
        server.stop().await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(client.models().await.is_err(), "it still runs");
    }
}
