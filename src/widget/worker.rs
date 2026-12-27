//! Shows the small figure that works next to the send button. Like the pista, it keeps the time by
//! itself.

use crate::buddy::{
    mood::Mood,
    worker::{self, Ink, Worker},
};
use iced::{
    Element, Event, Length, Rectangle, Renderer, Size, Theme,
    advanced::{
        Clipboard, Layout, Shell, Widget,
        image::{FilterMethod, Handle, Image, Renderer as _},
        layout, renderer,
        widget::{Tree, tree},
    },
    mouse, window,
};
use std::time::{Duration, Instant};

/// How many pictures it shows in a second.
const FRAMES: f32 = 16.0;

pub struct Figure {
    worker: Worker,
    mood: Mood,
    ink: Ink,
    size: f32,
}

pub fn figure(worker: Worker, mood: Mood, ink: Ink, size: f32) -> Figure {
    Figure {
        worker,
        mood,
        ink,
        size,
    }
}

struct State {
    /// What is on the screen, and since when.
    shown: Option<(Worker, Mood, Ink)>,
    since: Instant,
    picture: Option<Handle>,
    drawn: Option<Instant>,
}

impl<Message> Widget<Message, Theme, Renderer> for Figure {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            shown: None,
            since: Instant::now(),
            picture: None,
            drawn: None,
        })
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
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else {
            return;
        };
        let state = tree.state.downcast_mut::<State>();
        let frame = Duration::from_secs_f32(1.0 / FRAMES);
        let wanted = (self.worker, self.mood, self.ink);
        let new = state.shown != Some(wanted);
        if new {
            state.shown = Some(wanted);
            state.since = *now;
        }
        let due = state.drawn.map_or(*now, |drawn| drawn + frame);
        // A little early is fine, because the clock is never exact.
        if new || *now + Duration::from_millis(4) >= due {
            let t = now.saturating_duration_since(state.since).as_secs_f32();
            let pixels = (self.size * 2.0) as u32;
            let picture = worker::draw(self.worker, self.mood, self.ink, t, pixels);
            state.picture = Some(Handle::from_rgba(pixels, pixels, picture));
            state.drawn = Some(*now);
            shell.request_redraw_at(*now + frame);
        } else {
            shell.request_redraw_at(due);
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

impl<'a, Message: 'a> From<Figure> for Element<'a, Message> {
    fn from(figure: Figure) -> Self {
        Element::new(figure)
    }
}
