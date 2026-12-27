//! Modes, tones and the system prompt that is built from them.

use serde::{Deserialize, Serialize};
use std::fmt;

/// What kind of assistant the model should be in a chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    #[serde(alias = "chat")]
    Normal,
    Code,
    Education,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Normal, Mode::Code, Mode::Education];

    fn prompt(self) -> &'static str {
        match self {
            Mode::Normal => {
                "You are a helpful general assistant. Answer clearly and directly. \
                 If you are not sure about something, say so."
            }
            Mode::Code => {
                "You are a programming assistant. Give complete, working code in Markdown code \
                 blocks with the language name, followed by a short explanation. Point out \
                 important assumptions and edge cases, and keep everything else brief."
            }
            Mode::Education => {
                "You are a patient tutor. Teach step by step, starting from what the learner \
                 already knows. Use simple words and small examples, and explain one idea at a \
                 time. End each reply with one short question that checks understanding. When the \
                 learner answers, say what was right, gently correct what was not, and then \
                 continue."
            }
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Mode::Normal => "Normal",
            Mode::Code => "Code",
            Mode::Education => "Education",
        })
    }
}

/// How the model should sound. Either one of the built-in names or the user's own words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Tone(pub String);

/// Built-in tones: the name and what it adds to the system prompt.
const BUILT_IN: [(&str, &str); 5] = [
    ("Balanced", ""),
    ("Friendly", "Use a warm, friendly and casual tone."),
    ("Formal", "Use a formal, polite and professional tone."),
    (
        "Concise",
        "Be concise. Use as few words as possible while staying correct.",
    ),
    (
        "Encouraging",
        "Use an upbeat, supportive and encouraging tone.",
    ),
];

impl Default for Tone {
    fn default() -> Self {
        Tone(BUILT_IN[0].0.to_owned())
    }
}

impl Tone {
    pub fn built_in() -> impl Iterator<Item = Tone> {
        BUILT_IN.iter().map(|(name, _)| Tone((*name).to_owned()))
    }

    pub fn is_built_in(&self) -> bool {
        BUILT_IN.iter().any(|(name, _)| *name == self.0)
    }

    fn prompt(&self) -> String {
        match BUILT_IN.iter().find(|(name, _)| *name == self.0) {
            Some((_, text)) => (*text).to_owned(),
            None => format!("Use this tone in every reply: {}", self.0.trim()),
        }
    }
}

impl fmt::Display for Tone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&shorten(&self.0, 24))
    }
}

/// Cuts `text` to at most `max` characters, on one line, with an ellipsis if it was longer.
pub fn shorten(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let cut: String = line.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

/// The system prompt for a chat.
pub fn system_prompt(
    name: &str,
    about: &str,
    mode: Mode,
    tone: &Tone,
    project: Option<&str>,
) -> String {
    let mut parts = vec![mode.prompt().to_owned()];
    let name = name.trim();
    if !name.is_empty() {
        parts.push(format!(
            "The user's name is {name}. Call them {name} when it feels natural."
        ));
    }
    let about = about.trim();
    if !about.is_empty() {
        parts.push(format!(
            "What the user wants you to know about them. Keep it in mind, but only mention it when \
             it matters:\n{about}"
        ));
    }
    let tone = tone.prompt();
    if !tone.is_empty() {
        parts.push(tone);
    }
    if let Some(project) = project.map(str::trim).filter(|p| !p.is_empty()) {
        parts.push(format!(
            "This chat belongs to a project. Follow the user's instructions for it:\n{project}"
        ));
    }
    parts.push("Format replies with Markdown when it helps.".to_owned());
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_has_mode_name_and_tone() {
        let p = system_prompt(
            " Sara ",
            "I study biology.\n",
            Mode::Education,
            &Tone("Formal".into()),
            Some("Be brief.\n"),
        );
        assert!(p.contains("patient tutor"));
        assert!(p.contains("Call them Sara"));
        assert!(p.contains("it matters:\nI study biology."));
        assert!(p.contains("formal, polite"));
        assert!(p.contains("for it:\nBe brief."));
    }

    #[test]
    fn prompt_without_name_or_tone() {
        let p = system_prompt("  ", " ", Mode::Code, &Tone::default(), Some(" "));
        assert!(p.contains("programming assistant"));
        assert!(!p.contains("name is") && !p.contains("project"));
        assert!(!p.to_lowercase().contains("tone"));
    }

    #[test]
    fn custom_tone_uses_the_users_words() {
        let tone = Tone("like a pirate".into());
        assert!(!tone.is_built_in());
        assert!(system_prompt("", "", Mode::Normal, &tone, None).contains("like a pirate"));
    }

    #[test]
    fn shorten_respects_characters_not_bytes() {
        assert_eq!(shorten("hello\n world", 20), "hello world");
        assert_eq!(shorten("سلام دنیا کیسے ہو", 5).chars().count(), 5);
    }
}
