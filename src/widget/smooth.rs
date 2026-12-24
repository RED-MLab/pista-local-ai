//! Makes the mouse wheel glide instead of jumping line by line.
//!
//! It wraps a scrollable, collects wheel steps, and passes them on in small pieces, one per
//! drawn frame. Touchpads already send small steps, so those go straight through.

use iced::{
    Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, overlay, renderer,
        widget::{Operation, Tree, tree},
    },
    mouse::{self, ScrollDelta},
    window,
};
use std::time::{Duration, Instant};

/// How far one step of the wheel moves, in pixels.
const STEP: f32 = 90.0;
/// How quickly the movement slows down. Higher is snappier.
const SPEED: f32 = 14.0;
/// Time between two drawn frames. Without a limit, drawing would use a whole CPU core.
const FRAME: Duration = Duration::from_millis(16);

pub fn smooth<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(Smooth {
        content: content.into(),
    })
}

struct Smooth<'a, Message> {
    content: Element<'a, Message>,
}

#[derive(Default)]
struct State {
    /// Distance that still has to be scrolled.
    left: Vector,
    last_frame: Option<Instant>,
}

impl State {
    /// The part of the remaining distance to move after `seconds`.
    fn advance(&mut self, seconds: f32) -> Vector {
        let share = 1.0 - (-SPEED * seconds).exp();
        let mut step = self.left * share;
        if (self.left.x - step.x).abs() < 0.5 && (self.left.y - step.y).abs() < 0.5 {
            step = self.left;
        }
        self.left -= step;
        step
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Smooth<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let mut pass_on = |event: &Event, shell: &mut Shell<'_, Message>| {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        };

        match event {
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: ScrollDelta::Lines { x, y },
            }) if cursor.is_over(layout.bounds()) => {
                let more = Vector::new(*x, *y) * STEP;
                // Turning the wheel the other way takes effect at once.
                if more.y * state.left.y < 0.0 {
                    state.left = Vector::ZERO;
                }
                state.left += more;
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            Event::Mouse(mouse::Event::ButtonPressed(_)) => state.left = Vector::ZERO,
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.left == Vector::ZERO {
                    state.last_frame = None;
                } else if state.last_frame.is_none_or(|last| last < *now) {
                    let seconds = state
                        .last_frame
                        .map_or(1.0 / 60.0, |last| (*now - last).as_secs_f32().min(0.1));
                    state.last_frame = Some(*now);
                    let step = state.advance(seconds);
                    let moved = Event::Mouse(mouse::Event::WheelScrolled {
                        delta: ScrollDelta::Pixels {
                            x: step.x,
                            y: step.y,
                        },
                    });
                    pass_on(&moved, shell);
                    shell.request_redraw_at(*now + FRAME);
                } else {
                    // Iced repeats this event when a message changed the page. The frame was
                    // already handled, but the next one still has to be asked for.
                    shell.request_redraw_at(*now + FRAME);
                }
            }
            _ => {}
        }
        pass_on(event, shell);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolls_the_whole_distance_and_then_stops() {
        let mut state = State {
            left: Vector::new(0.0, 270.0),
            last_frame: None,
        };
        let mut moved = 0.0;
        let mut frames = 0;
        let mut last = f32::MAX;
        while state.left != Vector::ZERO {
            let step = state.advance(1.0 / 60.0).y;
            assert!(step > 0.0 && step <= last + 0.5, "it only slows down");
            last = step;
            moved += step;
            frames += 1;
        }
        assert!((moved - 270.0).abs() < 0.01);
        assert!((10..60).contains(&frames), "{frames} frames");
    }
}
