//! The guide for people who are new to local AI. Its text is in `assets/guide.md`.

use crate::{store::Store, system::SHORTCUT_KEY};
use iced::widget::markdown;

pub struct Section {
    pub title: &'static str,
    pub text: markdown::Content,
}

/// The sections, which are only read when the guide is opened for the first time.
#[derive(Default)]
pub struct Guide {
    pub sections: Vec<Section>,
    pub current: usize,
}

impl Guide {
    pub fn load(&mut self) {
        if self.sections.is_empty() {
            let folder = Store::default_dir().display().to_string();
            self.sections = parts()
                .map(|(title, text)| Section {
                    title,
                    text: markdown::Content::parse(
                        &text
                            .replace("{folder}", &folder)
                            .replace("Ctrl +", &format!("{SHORTCUT_KEY} +")),
                    ),
                })
                .collect();
        }
    }

    pub fn open(&mut self, index: usize) {
        if index < self.sections.len() {
            self.current = index;
        }
    }

    /// The first section with this title.
    pub fn find(&self, title: &str) -> Option<usize> {
        self.sections.iter().position(|s| s.title == title)
    }
}

/// Each heading with the text below it.
fn parts() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("../assets/guide.md")
        .trim_start_matches("# ")
        .split("\n# ")
        .filter_map(|part| part.split_once('\n'))
        // Windows may add another character to the end of each line.
        .map(|(title, text)| (title.trim_end(), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_has_a_title_and_text() {
        let all: Vec<_> = parts().collect();
        assert!(all.len() > 10);
        for (title, text) in all {
            assert!(!title.contains('#') && !text.trim().is_empty(), "{title}");
        }
        let mut guide = Guide::default();
        guide.load();
        guide.open(2);
        guide.open(999);
        assert_eq!(guide.current, 2);
        // The info boxes of the app link to these.
        for title in [
            "First steps",
            "Projects",
            "Documents",
            "Pictures",
            "Make it yours",
        ] {
            assert!(guide.find(title).is_some(), "{title}");
        }
    }
}
