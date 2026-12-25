//! The list of popular models in `assets/models.json`, and what suits this computer.

use crate::{
    ollama::Model,
    prompt::Mode,
    system::{Fit, Room},
};
use serde::Deserialize;
use std::sync::LazyLock;

/// The context that the numbers for the memory were measured with.
const USUAL_CONTEXT: u32 = 4096;

/// What a model is best for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shelf {
    Chat,
    Code,
    Education,
    Vision,
}

impl Shelf {
    pub const ALL: [Shelf; 4] = [Shelf::Chat, Shelf::Code, Shelf::Education, Shelf::Vision];

    pub fn label(self) -> &'static str {
        match self {
            Shelf::Chat => "Chat",
            Shelf::Code => "Code",
            Shelf::Education => "Education",
            Shelf::Vision => "Pictures",
        }
    }

    pub fn mode(self) -> Mode {
        match self {
            Shelf::Chat | Shelf::Vision => Mode::Normal,
            Shelf::Code => Mode::Code,
            Shelf::Education => Mode::Education,
        }
    }
}

impl From<Mode> for Shelf {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Normal => Shelf::Chat,
            Mode::Code => Shelf::Code,
            Mode::Education => Shelf::Education,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct Family {
    pub name: String,
    pub category: Shelf,
    pub about: String,
    /// Whether it can reason before it answers.
    #[serde(default)]
    pub thinks: bool,
    pub sizes: Vec<Size>,
}

/// One size of a model, such as 3B, which means three billion parameters.
#[derive(Debug, Deserialize)]
pub struct Size {
    pub size: String,
    /// Roughly how good its answers are, to compare the models of one category. This is an
    /// estimate, made from the size and the age of the model.
    pub score: u32,
    /// Whether it understands pictures.
    #[serde(default)]
    pub vision: bool,
    pub options: Vec<Choice>,
}

/// One file to download.
#[derive(Debug, Deserialize)]
pub struct Choice {
    /// How much it was compressed, for example q4_K_M. "standard" means that the name doesn't say.
    pub quant: String,
    /// The full name for Ollama.
    pub tag: String,
    download_gb: f64,
}

impl Choice {
    pub fn bytes(&self) -> u64 {
        (self.download_gb * 1e9) as u64
    }

    /// What it needs in RAM or graphics memory.
    pub fn memory(&self, context: u32) -> u64 {
        memory_needed(self.bytes(), context)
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
            Some(match choice.quant.as_str() {
                "standard" => format!("{} {}", family.name, size.size),
                quant => format!("{} {} {quant}", family.name, size.size),
            })
        } else if is_short(name, choice, size) {
            Some(format!("{} {}", family.name, size.size))
        } else {
            None
        }
    })
}

/// Whether an installed model understands pictures, going by its name.
pub fn sees(name: &str) -> bool {
    if family(name).is_some() {
        return choices().any(|(_, size, choice)| {
            size.vision && (choice.tag == name || is_short(name, choice, size))
        });
    }
    let name = name.to_lowercase();
    ["llava", "vision", "-vl", "vl:", "moondream", "minicpm-v"]
        .iter()
        .any(|w| name.contains(w))
}

/// Whether an installed model can reason before it answers, going by its name.
pub fn thinks(name: &str) -> bool {
    family(name).is_some_and(|f| f.thinks)
}

fn family(name: &str) -> Option<&'static Family> {
    FAMILIES.iter().find(|f| {
        let mut options = f.sizes.iter().flat_map(|s| &s.options);
        options.any(|c| repo(&c.tag) == repo(name))
    })
}

/// The mode that an installed model is best for.
pub fn category(name: &str) -> Mode {
    if let Some(family) = family(name) {
        return family.category.mode();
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

/// What a model of this size needs: the file itself, plus room for the conversation. Twice the
/// context needs twice the room for it.
pub fn memory_needed(size: u64, context: u32) -> u64 {
    let more = u64::from(context.saturating_sub(USUAL_CONTEXT));
    size + size / 20 + 600_000_000 + (size / 14 + 150_000_000) * more / u64::from(USUAL_CONTEXT)
}

/// A suggestion for this computer.
#[derive(Debug, Clone, Copy)]
pub struct Pick {
    pub title: &'static str,
    pub family: &'static Family,
    pub size: &'static Size,
    pub choice: &'static Choice,
}

/// What to install first from a shelf: the best model that runs well here, and a quicker one.
pub fn picks(shelf: Shelf, room: Room, context: u32) -> Vec<Pick> {
    // Models from the other shelves that understand pictures are good for that too.
    let on_shelf: Vec<_> = choices()
        .filter(|(f, size, _)| f.category == shelf || (shelf == Shelf::Vision && size.vision))
        .collect();
    let fine = |limit: u64| {
        on_shelf
            .iter()
            .filter(|(_, _, c)| {
                let needed = c.memory(context);
                c.bytes() <= limit && room.fit(needed).is_fine() && room.is_quick(needed)
            })
            // With the same knowledge, the smaller file is the better choice.
            .max_by_key(|(_, size, c)| (size.score, std::cmp::Reverse(c.bytes())))
            .copied()
    };
    let pick = |title, (family, size, choice)| Pick {
        title,
        family,
        size,
        choice,
    };
    let Some(best) = fine(u64::MAX) else {
        // Nothing fits well, so at least show what has the best chance.
        let smallest = on_shelf.iter().min_by_key(|(_, _, c)| c.bytes()).copied();
        return smallest
            .filter(|(_, _, c)| room.fit(c.memory(context)) != Fit::TooBig)
            .map(|found| pick("Smallest one", found))
            .into_iter()
            .collect();
    };
    let quicker = fine(best.2.bytes() * 3 / 5);
    std::iter::once(pick("Best for this computer", best))
        .chain(quicker.map(|found| pick("Smaller and quicker", found)))
        .collect()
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
        for shelf in Shelf::ALL {
            assert!(
                families.iter().any(|f| f.category == shelf),
                "{shelf:?} is empty"
            );
        }
        let mut tags = HashSet::new();
        for (family, size, choice) in choices() {
            assert!(tags.insert(&choice.tag), "{} is there twice", choice.tag);
            let standard = choice.quant == "standard";
            assert!(
                standard || choice.tag.ends_with(&choice.quant),
                "{}",
                choice.tag
            );
            let short = format!(":{}", size.size.to_lowercase());
            assert!(size.vision || family.category != Shelf::Vision);
            assert!(
                choice.tag.contains(&short),
                "{} is not {}",
                choice.tag,
                size.size
            );
            assert!(!family.about.is_empty() && !size.options.is_empty());

            // A wrong number in the file would give a strange number of bits per parameter.
            // Sizes like E4B only say how big the model feels.
            if size.size.starts_with('E') {
                continue;
            }
            let billions: f64 = size.size.trim_end_matches('B').parse().unwrap();
            // The part that understands pictures adds up to 1 GB.
            let extra = if size.vision { 1.0 } else { 0.0 };
            let bits = choice.download_gb * 8.0 / billions;
            let expected = match choice.quant.as_str() {
                "q4_K_M" => 4.4..7.0,
                "q5_K_M" => 5.2..8.0,
                "q8_0" => 8.2..11.5,
                "standard" => 4.0..7.5,
                other => panic!("unknown quantization {other}"),
            };
            let expected = expected.start..expected.end + extra * 8.0 / billions;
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

    const GB: u64 = 1_000_000_000;

    #[test]
    fn an_8_gb_laptop_gets_sensible_advice() {
        // What Linux reports on such a laptop, because the graphics chip takes a part.
        let room = Room {
            ram: 8_200_000_000,
            vram: 0,
            ..Room::default()
        };
        let of = |tag| room.fit(find(tag).unwrap().memory(4096));
        assert_eq!(of("llama3.2:3b-instruct-q4_K_M"), Fit::Good);
        assert_eq!(of("qwen2.5-coder:1.5b-instruct-q8_0"), Fit::Good);
        if cfg!(unix) {
            assert!(matches!(of("qwen2.5:7b-instruct-q4_K_M"), Fit::Tight(_)));
        }
        assert_eq!(of("qwen2.5:14b-instruct-q4_K_M"), Fit::TooBig);
    }

    #[test]
    fn every_computer_gets_a_pick_that_runs_well() {
        let size = |ram, vram, shelf| {
            let picks = picks(
                shelf,
                Room {
                    ram: ram * GB,
                    vram: vram * GB,
                    ..Room::default()
                },
                4096,
            );
            assert!(picks.len() > 1, "{ram} GB");
            assert!(picks[1].choice.bytes() < picks[0].choice.bytes());
            picks[0].choice.bytes() / GB
        };
        for shelf in Shelf::ALL {
            let small = size(8, 0, shelf);
            assert!((1..5).contains(&small), "{shelf:?}: {small} GB");
            // More memory never gives a smaller recommendation.
            let bigger = [(16, 0), (16, 12), (32, 24), (128, 96)].map(|(r, v)| size(r, v, shelf));
            assert!(
                small <= bigger[0] && bigger.is_sorted(),
                "{shelf:?}: {bigger:?}"
            );
        }
        // A graphics card with 12 GB is quick with models up to 14B, not with 27B.
        let gamer = Room {
            ram: 16 * GB,
            vram: 12 * GB,
            ..Room::default()
        };
        let best = picks(Shelf::Chat, gamer, gamer.context())[0];
        assert!(best.choice.bytes() < 12 * GB, "{}", best.choice.tag);
        let tiny = Room {
            ram: 4 * GB,
            vram: 0,
            ..Room::default()
        };
        assert!(!picks(Shelf::Chat, tiny, 4096).is_empty());
        assert!(
            picks(
                Shelf::Chat,
                Room {
                    ram: GB,
                    vram: 0,
                    ..Room::default()
                },
                4096
            )
            .is_empty()
        );
    }

    #[test]
    fn more_context_needs_more_memory() {
        let needed = |context| memory_needed(5 * GB, context);
        assert_eq!(needed(2048), needed(4096));
        assert!(needed(8192) > needed(4096) + 400_000_000);
        assert!(needed(32768) < 11 * GB);
    }

    #[test]
    fn models_that_see_or_think_are_known() {
        assert!(sees("qwen3-vl:4b-instruct-q4_K_M") && sees("gemma3:4b") && sees("llava:7b"));
        assert!(!sees("gemma3:1b") && !sees("llama3.2:3b") && !sees("mistral:7b"));
        assert!(thinks("qwen3:4b") && thinks("gpt-oss:20b") && !thinks("llama3.2:3b"));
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
}
