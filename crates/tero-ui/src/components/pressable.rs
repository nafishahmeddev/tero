//! A clickable surface that knows both a click and a double click: cards
//! and rows where a click selects and a double click opens (connect, run).
//!
//! iced's `button` takes the press for itself, so a `mouse_area` around it
//! never sees the second click; this widget does both and draws itself
//! with the button style classes, so it looks and hovers like a button.
use crate::style::button::Class;
use crate::{Element, Theme};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse as amouse, overlay};
use iced::widget::button::{Catalog, Status};
use iced::{
    Background, Color, Element as IcedElement, Event, Length, Padding, Rectangle, Size, Vector,
    mouse, window,
};

/// A surface with content, pressed once to select, twice to open.
pub struct Pressable<'a, M> {
    content: Element<'a, M>,
    class: Class,
    padding: Padding,
    width: Length,
    on_press: Option<M>,
    on_double_press: Option<M>,
    /// Pressed, told where: the point just under the surface's left
    /// edge, where a menu it opens should drop from.
    on_press_at: Option<Box<dyn Fn(iced::Point) -> M + 'a>>,
    /// Right-clicked, told where the pointer is (its context menu).
    on_menu: Option<Box<dyn Fn(iced::Point) -> M + 'a>>,
}

#[derive(Default)]
struct State {
    pressed: bool,
    previous: Option<amouse::Click>,
    status: Option<Status>,
}

impl<'a, M: Clone + 'a> Pressable<'a, M> {
    pub fn new(content: impl Into<Element<'a, M>>, class: Class) -> Self {
        Self {
            content: content.into(),
            class,
            padding: Padding::ZERO,
            width: Length::Fill,
            on_press: None,
            on_double_press: None,
            on_press_at: None,
            on_menu: None,
        }
    }

    /// A right click, with the pointer's position for the menu it opens.
    pub fn on_menu(mut self, f: impl Fn(iced::Point) -> M + 'a) -> Self {
        self.on_menu = Some(Box::new(f));
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn on_press(mut self, message: M) -> Self {
        self.on_press = Some(message);
        self
    }

    pub fn on_press_maybe(mut self, message: Option<M>) -> Self {
        self.on_press = message;
        self
    }

    pub fn on_double_press(mut self, message: M) -> Self {
        self.on_double_press = Some(message);
        self
    }

    /// A press that opens something anchored under this surface.
    pub fn on_press_at(mut self, f: impl Fn(iced::Point) -> M + 'a) -> Self {
        self.on_press_at = Some(Box::new(f));
        self
    }

    fn enabled(&self) -> bool {
        self.on_press.is_some() || self.on_double_press.is_some() || self.on_press_at.is_some()
    }
}

impl<'a, M: Clone + 'a> Widget<M, Theme, iced::Renderer> for Pressable<'a, M> {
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
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::padded(limits, self.width, Length::Shrink, self.padding, |limits| {
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, limits)
        })
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        if let Some(content) = layout.children().next() {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                content,
                renderer,
                operation,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: amouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Some(content) = layout.children().next() {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                content,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<State>();
        if !shell.is_event_captured() && self.enabled() {
            match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    if let Some(at) = cursor.position_over(bounds) {
                        state.pressed = true;
                        let click = amouse::Click::new(at, mouse::Button::Left, state.previous);
                        if click.kind() == amouse::click::Kind::Double
                            && let Some(m) = &self.on_double_press
                        {
                            shell.publish(m.clone());
                        }
                        state.previous = Some(click);
                        shell.capture_event();
                    }
                }
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                    if let (Some(at), Some(f)) = (cursor.position_over(bounds), &self.on_menu) {
                        shell.publish(f(at));
                        shell.capture_event();
                    }
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                    if state.pressed =>
                {
                    state.pressed = false;
                    if cursor.is_over(bounds) {
                        if let Some(m) = &self.on_press {
                            shell.publish(m.clone());
                        }
                        if let Some(f) = &self.on_press_at {
                            shell.publish(f(iced::Point::new(
                                bounds.x,
                                bounds.y + bounds.height + crate::tokens::space::XS,
                            )));
                        }
                    }
                    shell.capture_event();
                }
                _ => {}
            }
        }
        let status = if !self.enabled() {
            Status::Disabled
        } else if cursor.is_over(bounds) {
            if state.pressed {
                Status::Pressed
            } else {
                Status::Hovered
            }
        } else {
            Status::Active
        };
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            state.status = Some(status);
        } else if state.status.is_some_and(|s| s != status) {
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: amouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        let state = tree.state.downcast_ref::<State>();
        let style = Catalog::style(theme, &self.class, state.status.unwrap_or(Status::Active));
        renderer.fill_quad(
            Quad {
                bounds: layout.bounds(),
                border: style.border,
                shadow: style.shadow,
                snap: style.snap,
            },
            style
                .background
                .unwrap_or(Background::Color(Color::TRANSPARENT)),
        );
        if let Some(content) = layout.children().next() {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                &renderer::Style {
                    text_color: style.text_color,
                },
                content,
                cursor,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: amouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> amouse::Interaction {
        let inner = layout.children().next().map(|content| {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                content,
                cursor,
                viewport,
                renderer,
            )
        });
        match inner {
            Some(i) if i != amouse::Interaction::None => i,
            _ if self.enabled() && cursor.is_over(layout.bounds()) => amouse::Interaction::Pointer,
            _ => amouse::Interaction::None,
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, iced::Renderer>> {
        let content = layout.children().next()?;
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            content,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, M: Clone + 'a> From<Pressable<'a, M>> for Element<'a, M> {
    fn from(p: Pressable<'a, M>) -> Self {
        IcedElement::new(p)
    }
}
