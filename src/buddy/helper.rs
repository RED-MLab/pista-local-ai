//! The pista in the corner. It explains what the mouse is over, gives tips while nothing happens,
//! and says it aloud if the user likes that.

use super::{
    mood::Mood,
    voice::{Line, Player, Volume},
};
use crate::{
    app::{App, Message, Page},
    catalog::{self, Pick, Shelf},
    chat::Models,
    ollama::{Problem, bytes},
    store::Settings,
    system::Fit,
    widget::Speech,
};
use iced::Task;
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

/// How long the mouse has to stay on something before the pista explains it.
const PATIENCE: Duration = Duration::from_millis(550);
/// The same words are not said aloud again for this long.
const SAID: Duration = Duration::from_secs(600);
/// How long nothing happens before the first tip. Later ones take longer.
const QUIET: Duration = Duration::from_secs(70);

/// What the pista knows about something on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    /// The name of the line in `lines.json`.
    pub line: &'static str,
    /// What is special about this one, such as the size of a model.
    pub facts: Option<String>,
}

impl Hint {
    pub fn new(line: &'static str) -> Self {
        Hint { line, facts: None }
    }

    pub fn with(line: &'static str, facts: String) -> Self {
        Hint {
            line,
            facts: Some(facts),
        }
    }

    pub fn fit(fit: Fit, facts: String) -> Self {
        let line = match fit {
            Fit::Fast => "fit_fast",
            Fit::Good => "fit_good",
            Fit::Slow => "fit_slow",
            Fit::Tight(_) => "fit_tight",
            Fit::TooBig => "fit_too_big",
        };
        Hint::with(line, facts)
    }

    /// Explains names like q4_K_M.
    pub fn quant(quant: &str) -> Self {
        Hint::new(match quant.get(..2) {
            Some("q4") => "q4",
            Some("q5") => "q5",
            Some("q8") => "q8",
            _ => "quant_other",
        })
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    /// The mouse is over something, or not any more.
    Over(Hint),
    Away(Hint),
    /// The mouse stayed there.
    Stayed(u64),
    /// Enough time to read what was said.
    Read(u64),
    /// The user clicked the pista.
    Poke,
    /// Closes the bubble.
    Close,
    /// Switches the voice on or off.
    Mute,
    /// Sends the pista away. It can come back in the settings.
    GoAway,
    /// Time to look whether a tip would be good.
    Tick,
}

/// What the pista looks at after each change, to say something about news.
pub struct Facts {
    page: Page,
    busy: bool,
    problem: Option<Problem>,
    files: usize,
    models: Option<usize>,
}

impl Facts {
    pub fn of(app: &App) -> Self {
        Facts {
            page: app.page,
            busy: app.job.is_some(),
            problem: app.notice.as_ref().map(|n| n.failure.problem),
            files: app.pending.len(),
            models: match &app.models {
                Models::Ready(models) => Some(models.len()),
                _ => None,
            },
        }
    }
}

/// What is in the bubble.
pub struct Said {
    pub line: Line,
    pub facts: Option<String>,
    pub speech: Speech,
    /// A button for what the pista talks about.
    pub action: Option<(&'static str, Message)>,
}

pub struct Helper {
    pub said: Option<Said>,
    /// What to say after the current line.
    next: Option<Hint>,
    over: Option<Hint>,
    /// Count what was said and where the mouse was, to know which timers are too late.
    turn: u64,
    visits: u64,
    player: Player,
    /// Tests have no loudspeakers.
    pub may_talk: bool,
    heard: HashMap<&'static str, Instant>,
    last: Instant,
    pub tips: usize,
    pokes: usize,
    pub focused: bool,
}

impl Default for Helper {
    fn default() -> Self {
        Helper {
            said: None,
            next: None,
            over: None,
            turn: 0,
            visits: 0,
            player: Player::default(),
            may_talk: false,
            heard: HashMap::new(),
            last: Instant::now(),
            tips: 0,
            pokes: 0,
            focused: true,
        }
    }
}

impl Helper {
    fn greets(&self) -> bool {
        let said = self.said.as_ref();
        said.is_some_and(|said| said.line.name.starts_with("hello"))
    }
}

fn later(time: Duration, event: Event) -> Task<Message> {
    let wait = async move { tokio::time::sleep(time).await };
    Task::perform(wait, move |()| Message::Helper(event.clone()))
}

impl App {
    /// The mood of the pista in the corner.
    pub(crate) fn helper_mood(&self) -> Mood {
        self.helper
            .said
            .as_ref()
            .map_or(Mood::Idle, |s| s.line.mood)
    }

    fn may_help(&self) -> bool {
        // While the settings are open, the switch there counts.
        self.shown_settings().helper
    }

    /// Shows a line in the bubble, and says it if the user didn't hear it lately.
    pub(crate) fn say(&mut self, hint: Hint) -> Task<Message> {
        self.say_with(hint, None, false)
    }

    fn say_with(
        &mut self,
        hint: Hint,
        action: Option<(&'static str, Message)>,
        always_aloud: bool,
    ) -> Task<Message> {
        if !self.may_help() {
            return Task::none();
        }
        let Some(line) = Line::find(hint.line) else {
            return Task::none();
        };
        let now = Instant::now();
        let helper = &mut self.helper;
        helper.turn += 1;
        helper.last = now;
        helper.player.stop();

        let mut speech = Speech {
            since: now,
            loud: Arc::new([]),
            seconds: line.text.split_whitespace().count() as f32 * 0.26,
        };
        let volume = self.shown_settings().volume;
        let helper = &mut self.helper;
        let heard = helper.heard.get(line.name);
        let new = heard.is_none_or(|t| now.duration_since(*t) > SAID);
        // Nobody wants to hear stories while the computer works.
        let aloud =
            helper.may_talk && volume != Volume::Off && self.job.is_none() && (new || always_aloud);
        if aloud
            && let Some(sound) = line.sound()
            && helper.player.play(&sound, volume)
        {
            speech.loud = sound.loudness();
            speech.seconds = sound.seconds();
            helper.heard.insert(line.name, now);
        }
        // Facts and buttons need a little more time.
        let more = if hint.facts.is_some() { 3.0 } else { 0.0 };
        let read = speech.seconds.max(line.reading_time()) + 1.5 + more;
        let turn = helper.turn;
        helper.said = Some(Said {
            line,
            facts: hint.facts,
            speech,
            action,
        });
        later(Duration::from_secs_f32(read), Event::Read(turn))
    }

    /// The same for lines that must be heard.
    pub(crate) fn say_aloud(&mut self, line: &'static str) -> Task<Message> {
        self.say_with(Hint::new(line), None, true)
    }

    /// Ends what the pista says.
    pub(crate) fn hush(&mut self) {
        self.helper.said = None;
        self.helper.player.stop();
        self.helper.turn += 1;
    }

    /// Says something about what just changed.
    pub(crate) fn comment(&mut self, before: &Facts) -> Task<Message> {
        let now = Facts::of(self);
        if now.page != before.page || (now.busy && !before.busy) {
            // The bubble was about the old page, and may cover something new.
            self.hush();
            self.helper.next = None;
            self.helper.over = None;
        }
        let line = if now.problem.is_some() && now.problem != before.problem {
            match now.problem {
                Some(Problem::NotInstalled) => "no_ollama",
                Some(Problem::NotRunning) => "offline",
                _ => "problem",
            }
        } else if now.files > before.files {
            "files_added"
        } else if before
            .models
            .is_some_and(|n| now.models.is_some_and(|m| m > n))
        {
            "model_ready"
        } else {
            return Task::none();
        };
        if self.helper.greets() {
            self.helper.next = Some(Hint::new(line));
            return Task::none();
        }
        self.say(Hint::new(line))
    }

    /// Says hello when the app starts.
    pub(crate) fn greet(&mut self) -> Task<Message> {
        if self.settings.met {
            return self.say(Hint::new("hello_again"));
        }
        self.settings.met = true;
        self.save_settings();
        self.say(Hint::new("hello"))
    }

    pub(crate) fn helper_event(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Over(hint) => {
                self.helper.over = Some(hint);
                self.helper.visits += 1;
                return later(PATIENCE, Event::Stayed(self.helper.visits));
            }
            Event::Away(hint) => {
                if self.helper.over == Some(hint) {
                    self.helper.over = None;
                }
            }
            Event::Stayed(visit) => {
                // A mouse that happens to be there doesn't interrupt the hello.
                if visit == self.helper.visits
                    && !self.helper.greets()
                    && let Some(hint) = self.helper.over.clone()
                {
                    let same = self.helper.said.as_ref().is_some_and(|said| {
                        said.line.name == hint.line && said.facts == hint.facts
                    });
                    if !same {
                        return self.say(hint);
                    }
                }
            }
            Event::Read(turn) => {
                if turn == self.helper.turn {
                    self.hush();
                    if let Some(next) = self.helper.next.take() {
                        return self.say(next);
                    }
                }
            }
            Event::Poke => {
                let helper = &mut self.helper;
                helper.pokes += 1;
                // Every second click is a joke, the others are useful.
                if helper.pokes.is_multiple_of(2) {
                    return self.tip(true);
                }
                let jokes = Line::all("poke_");
                let number = helper.pokes / 2 % jokes.len().max(1);
                if let Some(joke) = jokes.get(number) {
                    return self.say_with(Hint::new(joke.name), None, true);
                }
            }
            Event::Close => {
                self.hush();
                self.helper.next = None;
                self.helper.over = None;
            }
            Event::Mute => {
                let off = self.settings.volume == Volume::Off;
                let volume = if off { Volume::Normal } else { Volume::Off };
                self.settings.volume = volume;
                self.edit_settings(|s| s.volume = volume);
                self.save_settings();
                if off {
                    return self.say_with(Hint::new("voice_on"), None, true);
                }
                self.helper.player.stop();
            }
            Event::GoAway => {
                self.hush();
                self.settings.helper = false;
                self.edit_settings(|s| s.helper = false);
                self.save_settings();
            }
            Event::Tick => {
                // Later tips come less often, up to every six minutes.
                let wait = QUIET.mul_f32(1.0 + self.helper.tips as f32 * 0.6);
                let wait = wait.min(Duration::from_secs(360));
                let waiting = self.job.is_none()
                    && self.dialog.is_none()
                    && self.setup.is_none()
                    && self.helper.said.is_none()
                    && self.helper.focused
                    && self.input.text().trim().is_empty();
                if waiting && self.helper.last.elapsed() > wait {
                    return self.tip(false);
                }
            }
        }
        Task::none()
    }

    /// The model that suits this computer best, unless it is installed already.
    fn best_pick(&self) -> Option<Pick> {
        let picks = catalog::picks(Shelf::Chat, self.room()?, self.client.context);
        picks
            .into_iter()
            .next()
            .filter(|p| p.choice.installed(p.size, self.models()).is_none())
    }

    /// Something useful, starting with what matters most right now.
    fn tip(&mut self, always_aloud: bool) -> Task<Message> {
        let problem = self.notice.as_ref().map(|n| n.failure.problem);
        if problem == Some(Problem::NotInstalled) {
            return self.say(Hint::new("no_ollama"));
        }
        if matches!(&self.models, Models::Ready(models) if models.is_empty()) {
            let action = Some(("Show me", Message::ShowModels(Shelf::Chat)));
            return self.say_with(Hint::new("no_model"), action, always_aloud);
        }
        let tips = Line::all("tip_");
        let number = self.helper.tips % tips.len().max(1);
        self.helper.tips += 1;
        let Some(tip) = tips.get(number) else {
            return Task::none();
        };
        let show = |label, message| Some((label, message));
        let (hint, action) = match tip.name {
            "tip_pick" => {
                let Some(pick) = self.best_pick() else {
                    return self.tip(always_aloud);
                };
                let facts = format!(
                    "{} {}, a {} download. {}",
                    pick.family.name,
                    pick.size.size,
                    bytes(pick.choice.bytes()),
                    pick.family.about
                );
                let action = (self.page != Page::Models)
                    .then_some(("Show me", Message::ShowModels(Shelf::Chat)));
                (Hint::with(tip.name, facts), action)
            }
            "tip_look" => (
                Hint::new(tip.name),
                show("Open it", Message::OpenSettingsAt(crate::app::Tab::Look)),
            ),
            "tip_pictures" => (
                Hint::new(tip.name),
                show("Show me", Message::ShowModels(Shelf::Vision)),
            ),
            name => (Hint::new(name), None),
        };
        self.say_with(hint, action, always_aloud)
    }

    /// The settings on the screen: those in the open window, or the saved ones.
    pub(crate) fn shown_settings(&self) -> &Settings {
        match &self.dialog {
            Some(crate::app::Dialog::Settings(edit)) => &edit.settings,
            _ => &self.settings,
        }
    }
}
