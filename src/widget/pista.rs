//! Shows the animated pista. It keeps the time by itself, so the rest of the app doesn't have to
//! be made again for every picture.

use crate::buddy::{
    draw::{self, Pose},
    mood::{self, Mood},
};
use iced::{
    Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        image::{FilterMethod, Handle, Image, Renderer as _},
        layout, renderer,
        widget::{Tree, tree},
    },
    mouse, window,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// How long it takes to go from one mood to the next, in seconds.
const CHANGE: f32 = 0.32;
/// After this time without a mouse or a key, the pista in the corner falls asleep.
const TIRED: Duration = Duration::from_secs(150);

/// Something that is being said, to move the mouth.
#[derive(Debug, Clone)]
pub struct Speech {
    pub since: Instant,
    /// How loud each of the 25 parts of a second is, from 0 to 255. Without sound it is empty.
    pub loud: Arc<[u8]>,
    pub seconds: f32,
}

pub struct Pista {
    mood: Mood,
    speech: Option<Speech>,
    size: f32,
    /// Whether it finds something to do by itself.
    playful: bool,
}

pub fn pista(mood: Mood, size: f32) -> Pista {
    Pista {
        mood,
        speech: None,
        size,
        playful: false,
    }
}

impl Pista {
    pub fn playful(mut self, playful: bool) -> Self {
        self.playful = playful;
        self
    }

    pub fn speech(mut self, speech: Option<Speech>) -> Self {
        self.speech = speech;
        self
    }
}

struct State {
    /// The mood on the screen, and since when.
    mood: Mood,
    since: Instant,
    /// The last pose before the mood changed.
    before: Option<Pose>,
    pose: Pose,
    picture: Option<Handle>,
    drawn: Option<Instant>,
    /// When the pista starts or ends something it does for fun.
    next: Instant,
    pastime: Option<Mood>,
    /// The last time that somebody used the mouse or the keyboard.
    touched: Instant,
    mouse: Option<Point>,
    focused: bool,
    dice: u32,
}

impl State {
    fn new() -> Self {
        let now = Instant::now();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(7, |d| d.subsec_nanos());
        State {
            mood: Mood::Idle,
            since: now,
            before: None,
            pose: Pose::default(),
            picture: None,
            drawn: None,
            next: now + Duration::from_secs(9),
            pastime: None,
            touched: now,
            mouse: None,
            focused: true,
            dice: seed | 1,
        }
    }

    /// A number from 0 to `below`, different every time.
    fn roll(&mut self, below: u32) -> u32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        self.dice % below.max(1)
    }

    /// What the pista should do now, if it may choose.
    fn play(&mut self, now: Instant) -> Mood {
        if now.saturating_duration_since(self.touched) > TIRED {
            self.pastime = None;
            self.next = now + Duration::from_secs(4);
            return Mood::Sleep;
        }
        if self.mood == Mood::Sleep {
            // It was woken up.
            self.pastime = Some(Mood::Stretch);
            self.next = now + Duration::from_secs(3);
        } else if now >= self.next {
            self.pastime = match self.pastime {
                Some(_) => {
                    self.next = now + Duration::from_millis(7000 + u64::from(self.roll(9000)));
                    None
                }
                None => {
                    let choice = self.roll(Mood::PASTIMES.len() as u32) as usize;
                    let (mood, seconds) = Mood::PASTIMES[choice];
                    self.next = now + Duration::from_secs_f32(seconds);
                    Some(mood)
                }
            };
        }
        self.pastime.unwrap_or_default()
    }

    /// Makes the picture for this moment.
    fn draw(&mut self, now: Instant, wanted: Mood, speech: Option<&Speech>, size: f32, at: Point) {
        if wanted != self.mood {
            self.before = Some(self.pose);
            self.mood = wanted;
            self.since = now;
        }
        let t = now.saturating_duration_since(self.since).as_secs_f32();
        let mut pose = self.mood.pose(t);
        if self.mood == Mood::Idle
            && let Some(mouse) = self.mouse
        {
            // The eyes follow the mouse.
            let (x, y) = (mouse.x - at.x, mouse.y - at.y);
            let far = x.hypot(y).max(1.0);
            let share = (far / 160.0).min(1.0) / far;
            pose.look = (x * share, y * share);
        }
        if let Some(speech) = speech {
            let spoken = now.saturating_duration_since(speech.since).as_secs_f32();
            if spoken < speech.seconds {
                let loud = match speech.loud.get((spoken * 25.0) as usize) {
                    Some(loud) => f32::from(*loud) / 255.0,
                    None if speech.loud.is_empty() => mood::chatter(spoken),
                    None => 0.0,
                };
                pose = mood::talking(pose, spoken, loud);
            }
        }
        if let Some(before) = self.before {
            if t < CHANGE {
                pose = before.towards(pose, t / CHANGE);
            } else {
                self.before = None;
            }
        }
        self.pose = pose;
        // Twice as many pixels, for screens that show things bigger.
        let pixels = (size * 2.0) as u32;
        self.picture = Some(Handle::from_rgba(
            pixels,
            pixels,
            draw::draw(&self.pose, t, pixels),
        ));
        self.drawn = Some(now);
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Pista {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new())
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.size.into(), self.size.into())
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.size, self.size))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::Mouse(event) => {
                state.touched = Instant::now();
                match event {
                    mouse::Event::CursorMoved { position } => state.mouse = Some(*position),
                    mouse::Event::CursorLeft => state.mouse = None,
                    _ => {}
                }
            }
            Event::Keyboard(_) => state.touched = Instant::now(),
            Event::Window(window::Event::Focused) => {
                state.focused = true;
                state.touched = Instant::now();
                shell.request_redraw();
            }
            Event::Window(window::Event::Unfocused) => state.focused = false,
            Event::Window(window::Event::RedrawRequested(now)) => {
                let talks = self.speech.as_ref().is_some_and(|s| {
                    now.saturating_duration_since(s.since).as_secs_f32() < s.seconds
                });
                let mood = if self.playful && self.mood == Mood::Idle && !talks {
                    state.play(*now)
                } else {
                    self.mood
                };
                let changing = mood != state.mood || state.before.is_some();
                let frames = if talks || changing {
                    20.0
                } else if state.focused {
                    mood.frames()
                } else {
                    // Another window is in use, so this one saves power.
                    mood.frames().min(6.0)
                };
                let frame = Duration::from_secs_f32(1.0 / frames);
                // The window is also drawn for other reasons, such as new words.
                let due = state.drawn.map_or(*now, |drawn| drawn + frame);
                // A little early is fine, because the clock is never exact.
                if *now + Duration::from_millis(4) >= due {
                    let middle = layout.bounds().center();
                    state.draw(*now, mood, self.speech.as_ref(), self.size, middle);
                    shell.request_redraw_at(*now + frame);
                } else {
                    shell.request_redraw_at(due);
                }
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        if let Some(picture) = &state.picture {
            let image = Image::new(picture.clone()).filter_method(FilterMethod::Linear);
            renderer.draw_image(image, layout.bounds(), *viewport);
        }
    }
}

impl<'a, Message: 'a> From<Pista> for Element<'a, Message> {
    fn from(pista: Pista) -> Self {
        Element::new(pista)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_plays_sleeps_and_wakes_up() {
        let start = Instant::now();
        let mut state = State::new();
        let mut seen = Vec::new();
        for second in 0..140 {
            let now = start + Duration::from_secs(second);
            let mood = state.play(now);
            state.mood = mood;
            if !seen.contains(&mood) {
                seen.push(mood);
            }
        }
        assert!(seen.contains(&Mood::Idle) && seen.len() > 3, "{seen:?}");
        let later = start + TIRED + Duration::from_secs(5);
        assert_eq!(state.play(later), Mood::Sleep);
        state.mood = Mood::Sleep;
        state.touched = later;
        assert_eq!(state.play(later), Mood::Stretch);
    }
}
