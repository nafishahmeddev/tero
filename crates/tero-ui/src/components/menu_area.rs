//! A right click on the free space of an area: what is in it (a card, a
//! row) answers its own right clicks first; a right click that nothing
//! took opens the area's menu, at the pointer.
use crate::Theme;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Vector};

pub struct MenuArea<'a, M> {
    content: Element<'a, M, Theme, Renderer>,
    on_menu: Box<dyn Fn(Point) -> M + 'a>,
}

/// `content`, with `on_menu` for a right click on its free space.
pub fn menu_area<'a, M>(
    content: impl Into<Element<'a, M, Theme, Renderer>>,
    on_menu: impl Fn(Point) -> M + 'a,
) -> MenuArea<'a, M> {
    MenuArea {
        content: content.into(),
        on_menu: Box::new(on_menu),
    }
}

impl<M> Widget<M, Theme, Renderer> for MenuArea<'_, M> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }
    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }
    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }
    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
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
        self.content.as_widget_mut().layout(tree, renderer, limits)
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
            .operate(tree, layout, renderer, operation);
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if shell.is_event_captured() {
            return;
        }
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) = event
            && let Some(at) = cursor.position_over(layout.bounds())
        {
            shell.publish((self.on_menu)(at));
            shell.capture_event();
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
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
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<MenuArea<'a, M>> for Element<'a, M, Theme, Renderer> {
    fn from(a: MenuArea<'a, M>) -> Self {
        Element::new(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headless::Canvas;
    use iced::widget::{column, container};

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Area,
        Card,
    }

    #[test]
    fn only_a_right_click_nothing_took_opens_the_area_menu() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let view = || -> Element<'static, Msg, Theme, Renderer> {
            menu_area(
                container(column![
                    crate::components::Pressable::new(
                        container(iced::widget::space())
                            .height(40.0)
                            .width(Length::Fill),
                        crate::style::button::Class::Nav { active: false },
                    )
                    .on_press(Msg::Card)
                    .on_menu(|_| Msg::Card)
                ])
                .width(200.0)
                .height(200.0),
                |_| Msg::Area,
            )
            .into()
        };
        let mut scene = canvas.scene(Size::new(200.0, 200.0));
        let right = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right));
        assert_eq!(
            scene.event(view(), right.clone(), Point::new(100.0, 20.0)),
            vec![Msg::Card]
        );
        assert_eq!(
            scene.event(view(), right, Point::new(100.0, 150.0)),
            vec![Msg::Area]
        );
    }
}
