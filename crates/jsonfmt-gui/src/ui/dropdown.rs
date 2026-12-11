//! An anchored drop-down: a control with a menu that opens below it (ADR 0015). iced 0.14 has
//! no menu widget, and `pick_list` cannot show disabled entries, separators or shortcuts, so
//! the in-window menu bar and the toolbar's Convert/Generate/Compare menus use this.
//!
//! The widget is *controlled*: the application decides whether the menu is open (one menu at
//! a time, in `App` state), so opening, closing and the chosen action are ordinary messages
//! that the state-transition tests cover. A press outside the open menu publishes
//! `on_dismiss`; a press on the menu's own control only dismisses (it is captured), so
//! clicking an open menu's title closes it instead of reopening it.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector, mouse, touch};

/// Gap between the control and its menu.
const GAP: f32 = 4.0;

pub struct DropDown<'a, Message> {
    control: Element<'a, Message>,
    menu: Element<'a, Message>,
    open: bool,
    on_dismiss: Message,
}

/// `control` with `menu` below it while `open`.
pub fn drop_down<'a, Message: Clone + 'a>(
    control: impl Into<Element<'a, Message>>,
    menu: impl Into<Element<'a, Message>>,
    open: bool,
    on_dismiss: Message,
) -> DropDown<'a, Message> {
    DropDown {
        control: control.into(),
        menu: menu.into(),
        open,
        on_dismiss,
    }
}

impl<Message> std::fmt::Debug for DropDown<'_, Message> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DropDown")
            .field("open", &self.open)
            .finish_non_exhaustive()
    }
}

impl<Message: Clone> Widget<Message, iced::Theme, iced::Renderer> for DropDown<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.control), Tree::new(&self.menu)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[self.control.as_widget(), self.menu.as_widget()]);
    }

    fn size(&self) -> Size<Length> {
        self.control.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.control.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.control
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.control.as_widget_mut().update(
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
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.control.as_widget().mouse_interaction(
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
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.control.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.control
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        let [control_tree, menu_tree] = tree.children.as_mut_slice() else {
            return None;
        };
        let control = self.control.as_widget_mut().overlay(
            control_tree,
            layout,
            renderer,
            viewport,
            translation,
        );
        if !self.open {
            return control;
        }
        let bounds = layout.bounds();
        let menu = overlay::Element::new(Box::new(MenuOverlay {
            anchor: Rectangle {
                x: bounds.x + translation.x,
                y: bounds.y + translation.y,
                ..bounds
            },
            menu: &mut self.menu,
            tree: menu_tree,
            on_dismiss: self.on_dismiss.clone(),
        }));
        Some(overlay::Group::with_children(control.into_iter().chain([menu]).collect()).overlay())
    }
}

impl<'a, Message: Clone + 'a> From<DropDown<'a, Message>> for Element<'a, Message> {
    fn from(d: DropDown<'a, Message>) -> Self {
        Element::new(d)
    }
}

struct MenuOverlay<'a, 'b, Message> {
    /// Bounds of the control, in window coordinates.
    anchor: Rectangle,
    menu: &'b mut Element<'a, Message>,
    tree: &'b mut Tree,
    on_dismiss: Message,
}

/// Where a menu of `size` goes below (or, without room, above) `anchor`, kept inside
/// `window`.
pub(crate) fn place(anchor: Rectangle, size: Size, window: Size) -> Point {
    let below = anchor.y + anchor.height + GAP;
    let y = if below + size.height <= window.height || anchor.y - GAP - size.height < 0.0 {
        below.min((window.height - size.height).max(0.0))
    } else {
        anchor.y - GAP - size.height
    };
    let x = anchor.x.min((window.width - size.width).max(0.0)).max(0.0);
    Point::new(x, y)
}

impl<Message: Clone> overlay::Overlay<Message, iced::Theme, iced::Renderer>
    for MenuOverlay<'_, '_, Message>
{
    fn layout(&mut self, renderer: &iced::Renderer, bounds: Size) -> layout::Node {
        let node = self.menu.as_widget_mut().layout(
            self.tree,
            renderer,
            &layout::Limits::new(Size::ZERO, bounds),
        );
        let at = place(self.anchor, node.size(), bounds);
        node.move_to(at)
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let pressed = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(touch::Event::FingerPressed { .. })
        );
        if pressed && !cursor.is_over(layout.bounds()) {
            shell.publish(self.on_dismiss.clone());
            // A press on this menu's own control only closes the menu.
            if cursor.is_over(self.anchor) {
                shell.capture_event();
            }
            return;
        }
        self.menu.as_widget_mut().update(
            self.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &layout.bounds(),
        );
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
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
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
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

    const WINDOW: Size = Size::new(800.0, 600.0);

    #[test]
    fn menus_open_below_their_control() {
        let anchor = Rectangle::new(Point::new(100.0, 10.0), Size::new(60.0, 30.0));
        assert_eq!(
            place(anchor, Size::new(200.0, 150.0), WINDOW),
            Point::new(100.0, 44.0)
        );
    }

    #[test]
    fn menus_stay_inside_the_window() {
        // Near the right edge: shifted left.
        let right = Rectangle::new(Point::new(700.0, 10.0), Size::new(60.0, 30.0));
        assert_eq!(place(right, Size::new(200.0, 100.0), WINDOW).x, 600.0);
        // Near the bottom: opens above.
        let low = Rectangle::new(Point::new(10.0, 500.0), Size::new(60.0, 30.0));
        assert_eq!(place(low, Size::new(100.0, 200.0), WINDOW).y, 296.0);
        // Taller than the room on either side: clamped to the window.
        let mid = Rectangle::new(Point::new(10.0, 250.0), Size::new(60.0, 30.0));
        let p = place(mid, Size::new(100.0, 590.0), WINDOW);
        assert!(p.y >= 0.0 && p.y + 590.0 <= WINDOW.height, "{p:?}");
    }
}
