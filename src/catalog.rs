//! The list of popular models in `assets/models.json`, and what fits in this computer's RAM.

use crate::{ollama::Model, prompt::Mode};
use serde::Deserialize;
use std::sync::LazyLock;

/// RAM that stays free for Linux and other apps. A model that needs more is not recommended.
const RESERVE: u64 = 3_000_000_000;

#[derive(Debug, Deserialize)]
pub struct Family {
    pub name: String,
    /// The mode that it is best for. The file says "chat" for the normal mode.
    pub category: Mode,
    pub about: String,
    pub sizes: Vec<Size>,
}

/// One size of a model, such as 3B, which means three billion parameters.
#[derive(Debug, Deserialize)]
pub struct Size {
    pub size: String,
    pub options: Vec<Choice>,
}

/// One file to download.
#[derive(Debug, Deserialize)]
pub struct Choice {
    /// How much it was compressed, for example q4_K_M.
    pub quant: String,
    /// The full name for Ollama.
    pub tag: String,
    download_gb: f64,
}

impl Choice {
    pub fn bytes(&self) -> u64 {
        (self.download_gb * 1e9) as u64
    }

    pub fn ram(&self) -> u64 {
        ram_needed(self.bytes())
    }

    /// Whether `model` is this one. Short names like `llama3.2:3b` count too.
    fn is(&self, size: &Size, model: &Model) -> bool {
        self.tag == model.name
            || (is_short(&model.name, self, size)
                && model.quant().eq_ignore_ascii_case(&self.quant))
    }

    pub fn installed<'a>(&self, size: &Size, models: &'a [Model]) -> Option<&'a Model> {
        models.iter().find(|m| self.is(size, m))
    }
}

/// The models in the list. A test makes sure that the file can be read.
pub static FAMILIES: LazyLock<Vec<Family>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/models.json")).unwrap_or_default()
});

fn repo(name: &str) -> &str {
    name.split_once(':').map_or(name, |(repo, _)| repo)
}

/// Whether `name` is just the model and its size, such as `llama3.2:3b`.
fn is_short(name: &str, choice: &Choice, size: &Size) -> bool {
    name.split_once(':')
        .is_some_and(|(r, tag)| r == repo(&choice.tag) && tag.eq_ignore_ascii_case(&size.size))
}

fn choices() -> impl Iterator<Item = (&'static Family, &'static Size, &'static Choice)> {
    FAMILIES.iter().flat_map(|family| {
        let sizes = family.sizes.iter();
        sizes.flat_map(move |size| {
            size.options
                .iter()
                .map(move |choice| (family, size, choice))
        })
    })
}

pub fn find(tag: &str) -> Option<&'static Choice> {
    choices().map(|(_, _, c)| c).find(|c| c.tag == tag)
}

/// A name that is easy to read, like `Llama 3.2 3B q4_K_M`, if the model is in the list.
pub fn friendly_name(name: &str) -> Option<String> {
    choices().find_map(|(family, size, choice)| {
        if choice.tag == name {
            Some(format!("{} {} {}", family.name, size.size, choice.quant))
        } else if is_short(name, choice, size) {
            Some(format!("{} {}", family.name, size.size))
        } else {
            None
        }
    })
}

/// The mode that an installed model is best for.
pub fn category(name: &str) -> Mode {
    if let Some(family) = FAMILIES.iter().find(|f| {
        let mut options = f.sizes.iter().flat_map(|s| &s.options);
        options.any(|c| repo(&c.tag) == repo(name))
    }) {
        return family.category;
    }
    // Models from elsewhere usually say what they are for.
    let name = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    if has(&["code", "coder", "starcoder", "devstral"]) {
        Mode::Code
    } else if has(&["phi", "math", "-r1", "reason", "qwq"]) {
        Mode::Education
    } else {
        Mode::Normal
    }
}

/// Models for `mode` first, otherwise in the same order.
pub fn best_first(models: &[Model], mode: Mode) -> Vec<Model> {
    let mut models = models.to_vec();
    models.sort_by_key(|m| category(&m.name) != mode);
    models
}

/// What a model of this size needs: the file itself, plus room for the conversation.
pub fn ram_needed(size: u64) -> u64 {
    size + size / 20 + 600_000_000
}

/// This computer's RAM, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ram {
    pub total: u64,
    /// What programs can still use.
    pub free: u64,
}

impl Ram {
    pub fn read() -> Option<Self> {
        Self::parse(&std::fs::read_to_string("/proc/meminfo").ok()?)
    }

    fn parse(meminfo: &str) -> Option<Self> {
        let get = |name: &str| -> Option<u64> {
            let line = meminfo.lines().find(|l| l.starts_with(name))?;
            let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
            Some(kib * 1024)
        };
        Some(Ram {
            total: get("MemTotal:")?,
            free: get("MemAvailable:")?,
        })
    }
}

/// Whether a model suits this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Good,
    /// It would leave only this much for everything else.
    Tight(u64),
    /// It needs more than there is.
    TooBig,
}

pub fn fit(needed: u64, total: u64) -> Fit {
    match total.checked_sub(needed) {
        None => Fit::TooBig,
        Some(left) if left < RESERVE => Fit::Tight(left),
        Some(_) => Fit::Good,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn model(name: &str, quant: &str) -> Model {
        let json = serde_json::json!({ "name": name, "details": { "quantization_level": quant } });
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn the_list_is_complete_and_makes_sense() {
        let families: Vec<Family> =
            serde_json::from_str(include_str!("../assets/models.json")).unwrap();
        for mode in Mode::ALL {
            assert!(
                families.iter().any(|f| f.category == mode),
                "{mode} is empty"
            );
        }
        let mut tags = HashSet::new();
        for (family, size, choice) in choices() {
            assert!(tags.insert(&choice.tag), "{} is there twice", choice.tag);
            assert!(choice.tag.ends_with(&choice.quant), "{}", choice.tag);
            let short = format!(":{}-", size.size.to_lowercase());
            assert!(
                choice.tag.contains(&short),
                "{} is not {}",
                choice.tag,
                size.size
            );
            assert!(!family.about.is_empty() && !size.options.is_empty());

            // A wrong number in the file would give a strange number of bits per parameter.
            let billions: f64 = size.size.trim_end_matches('B').parse().unwrap();
            let bits = choice.download_gb * 8.0 / billions;
            let expected = match choice.quant.as_str() {
                "q4_K_M" => 4.4..7.0,
                "q5_K_M" => 5.2..8.0,
                "q8_0" => 8.2..11.5,
                other => panic!("unknown quantization {other}"),
            };
            assert!(expected.contains(&bits), "{}: {bits:.1} bits", choice.tag);
        }
        for size in families.iter().flat_map(|f| &f.sizes) {
            assert!(
                size.options.is_sorted_by_key(Choice::bytes),
                "{}",
                size.size
            );
        }
    }

    #[test]
    fn an_8_gb_laptop_gets_sensible_advice() {
        // What Linux reports on such a laptop, because the graphics chip takes a part.
        let total = 8_200_000_000;
        let of = |tag| fit(find(tag).unwrap().ram(), total);
        assert_eq!(of("llama3.2:3b-instruct-q4_K_M"), Fit::Good);
        assert_eq!(of("qwen2.5-coder:1.5b-instruct-q8_0"), Fit::Good);
        assert!(matches!(of("qwen2.5:7b-instruct-q4_K_M"), Fit::Tight(_)));
        assert_eq!(of("qwen2.5:14b-instruct-q4_K_M"), Fit::TooBig);
    }

    #[test]
    fn installed_models_are_recognised() {
        let size = &FAMILIES[0].sizes[1];
        let choice = &size.options[0];
        assert_eq!(choice.tag, "llama3.2:3b-instruct-q4_K_M");
        assert!(choice.is(size, &model("llama3.2:3b-instruct-q4_K_M", "Q4_K_M")));
        assert!(choice.is(size, &model("llama3.2:3b", "Q4_K_M")));
        assert!(!choice.is(size, &model("llama3.2:3b", "Q8_0")));
        assert!(!choice.is(size, &model("llama3.2:1b", "Q4_K_M")));
        assert_eq!(friendly_name("llama3.2:3b").unwrap(), "Llama 3.2 3B");
        assert_eq!(
            friendly_name("phi4-mini:3.8b-q8_0").unwrap(),
            "Phi-4 Mini 3.8B q8_0"
        );
        assert_eq!(friendly_name("mistral:7b"), None);
    }

    #[test]
    fn models_for_the_mode_come_first() {
        assert_eq!(category("qwen2.5-coder:7b"), Mode::Code);
        assert_eq!(category("qwen2.5:7b"), Mode::Normal);
        assert_eq!(category("phi4-mini"), Mode::Education);
        assert_eq!(category("hf.co/x/CodeQwen-GGUF:Q4_K_M"), Mode::Code);
        let all = ["a", "phi4:14b", "qwen2.5-coder:3b", "z"].map(|n| model(n, ""));
        let names: Vec<_> = best_first(&all, Mode::Code)
            .into_iter()
            .map(|m| m.name)
            .collect();
        assert_eq!(names, ["qwen2.5-coder:3b", "a", "phi4:14b", "z"]);
    }

    #[test]
    fn ram_is_read() {
        let ram = Ram::parse("MemTotal:  8000 kB\nMemFree: 1 kB\nMemAvailable:   1000 kB\n");
        let expected = Ram {
            total: 8_192_000,
            free: 1_024_000,
        };
        assert_eq!(ram, Some(expected));
        assert!(Ram::read().is_some_and(|r| r.total > r.free));
    }
}
