//! A small menu that floats next to the button that opened it.

use iced::{
    Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, overlay, renderer,
        widget::{Operation, Tree},
    },
    keyboard::{self, key::Named},
    mouse,
};

/// Space between the button and its menu, and between the menu and the window edge.
const GAP: f32 = 4.0;

/// Shows `menu` next to `button`. A click outside or Escape sends `on_close`.
pub fn popover<'a, Message: Clone + 'a>(
    button: impl Into<Element<'a, Message>>,
    menu: Option<Element<'a, Message>>,
    on_close: Message,
) -> Element<'a, Message> {
    let mut children = vec![button.into()];
    children.extend(menu);
    Element::new(Popover { children, on_close })
}

struct Popover<'a, Message> {
    /// The button and, when open, the menu.
    children: Vec<Element<'a, Message>>,
    on_close: Message,
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Popover<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        self.children[0].as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.children[0].as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.children[0]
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
        self.children[0].as_widget_mut().operate(
            &mut tree.children[0],
            layout,
            renderer,
            operation,
        );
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
        self.children[0].as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.children[0].as_widget().mouse_interaction(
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
        self.children[0].as_widget().draw(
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
        _renderer: &Renderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let menu = self.children.get_mut(1)?;
        Some(overlay::Element::new(Box::new(Menu {
            menu,
            tree: tree.children.get_mut(1)?,
            button: layout.bounds() + translation,
            on_close: &self.on_close,
        })))
    }
}

struct Menu<'a, 'b, Message> {
    menu: &'b mut Element<'a, Message>,
    tree: &'b mut Tree,
    button: Rectangle,
    on_close: &'b Message,
}

/// Below the button if there is room, otherwise above it, and always inside the window.
fn place(button: Rectangle, menu: Size, window: Size) -> Point {
    let below = button.y + button.height + GAP;
    let y = if below + menu.height + GAP <= window.height {
        below
    } else {
        button.y - menu.height - GAP
    };
    Point::new(
        button.x.min(window.width - menu.width - GAP).max(GAP),
        y.min(window.height - menu.height - GAP).max(GAP),
    )
}

impl<Message: Clone> overlay::Overlay<Message, Theme, Renderer> for Menu<'_, '_, Message> {
    fn layout(&mut self, renderer: &Renderer, window: Size) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, window);
        let node = self
            .menu
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let position = place(self.button, node.size(), window);
        node.move_to(position)
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let bounds = layout.bounds();
        let close = match event {
            Event::Mouse(mouse::Event::ButtonPressed(_)) => !cursor.is_over(bounds),
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                *key == keyboard::Key::Named(Named::Escape)
            }
            _ => false,
        };
        if close {
            shell.publish(self.on_close.clone());
            shell.capture_event();
            return;
        }
        self.menu.as_widget_mut().update(
            self.tree, event, layout, cursor, renderer, clipboard, shell, &bounds,
        );
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.menu.as_widget().mouse_interaction(
            self.tree,
            layout,
            cursor,
            &layout.bounds(),
            renderer,
        )
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.menu.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &layout.bounds(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_stays_inside_the_window() {
        let window = Size::new(800.0, 600.0);
        let menu = Size::new(180.0, 200.0);
        let at = |x, y| {
            place(
                Rectangle::new(Point::new(x, y), Size::new(24.0, 24.0)),
                menu,
                window,
            )
        };
        assert_eq!(at(100.0, 100.0), Point::new(100.0, 128.0));
        assert_eq!(
            at(100.0, 500.0),
            Point::new(100.0, 296.0),
            "above the button"
        );
        assert_eq!(at(780.0, 100.0).x, 616.0);
        let tall = place(
            Rectangle::new(Point::new(0.0, 50.0), Size::new(24.0, 24.0)),
            Size::new(180.0, 590.0),
            window,
        );
        assert_eq!(tall.y, GAP.min(6.0));
    }
}
