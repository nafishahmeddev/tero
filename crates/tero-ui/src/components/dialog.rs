//! The large dialog (Settings): a section list at the left; at the right
//! the section's title, fixed, over its own scrolling content; a close
//! button at the top right.
//!
//! [`dialog_layer`] shows it over the window: a scrim behind it (flat,
//! no shadow: depth is the scrim, a hairline and a raised surface), the
//! window under it inert (no clicks, keys or focus reach it, and
//! whatever had the keyboard there has it again once the dialog closes).
//! It opens with a short fade and scale-in, drawn by the layer itself,
//! which asks for frames only while that runs.
use super::{Button, Size as ButtonSize, nav_item, scroll_padded, tip, typography};
use crate::style::{button::Class as Btn, container::Class as Box_};
use crate::{Element, Icon, Theme, tokens};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay};
use iced::widget::tooltip::Position;
use iced::widget::{column, container, row, rule};
use iced::{
    Event, Length, Padding, Point, Rectangle, Renderer, Size, Transformation, Vector, alignment,
    border, window,
};
use std::time::Instant;

/// One entry of the section list.
pub struct DialogSection<'a, M> {
    pub icon: Icon,
    pub label: &'a str,
    pub on_press: M,
}

/// The large dialog: `title` over the section list, `sections` with
/// `selected` raised, and the selected section's `subtitle` and `body`
/// at the right (the body scrolls on its own; the title stays).
pub fn large_dialog<'a, M: Clone + 'a>(
    title: &'a str,
    sections: Vec<DialogSection<'a, M>>,
    selected: usize,
    subtitle: &'a str,
    body: impl Into<Element<'a, M>>,
    on_close: M,
) -> Element<'a, M> {
    let heading = sections.get(selected).map_or(title, |s| s.label);
    let list = column(
        sections
            .into_iter()
            .enumerate()
            .map(|(i, s)| nav_item(s.icon, s.label, i == selected, s.on_press).into()),
    )
    .spacing(tokens::layout::NAV_SPACING);
    let nav = container(
        column![
            container(typography::label(title)).padding(Padding::ZERO.left(tokens::space::SM)),
            list
        ]
        .spacing(tokens::space::MD),
    )
    .padding(tokens::space::LG)
    .width(tokens::layout::DIALOG_NAV_WIDTH)
    .height(Length::Fill)
    .class(Box_::DialogNav);

    let close = tip(
        Button::icon_only(Icon::Close)
            .size(ButtonSize::Sm)
            .class(Btn::Ghost)
            .on_press(on_close),
        "Close  Esc",
        Position::Bottom,
    );
    let head = container(
        row![
            column![typography::title(heading), typography::small(subtitle)]
                .spacing(tokens::space::XXS)
                .width(Length::Fill),
            close,
        ]
        .spacing(tokens::space::MD)
        .align_y(alignment::Vertical::Top),
    )
    .padding(
        Padding::new(tokens::space::XL)
            .bottom(tokens::space::LG)
            .right(tokens::space::LG),
    );
    let content = column![
        head,
        rule::horizontal(1),
        scroll_padded(body, Padding::new(tokens::space::XL)).height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    container(row![nav, rule::vertical(1), content])
        .width(Length::Fill)
        .height(Length::Fill)
        .class(Box_::Modal)
        .into()
}

/// How the large dialog sits in a window `width` wide: centred at its
/// own size with room around it, or (a narrow window) as a sheet that
/// nearly fills it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    Centred,
    Sheet,
}

impl Fit {
    pub fn for_width(width: f32) -> Self {
        if width < tokens::layout::DIALOG_SHEET_BELOW {
            Fit::Sheet
        } else {
            Fit::Centred
        }
    }

    /// The dialog's size in a window of `window` size.
    pub fn size(self, window: Size) -> Size {
        let (margin, max) = match self {
            Fit::Centred => (
                tokens::layout::DIALOG_MARGIN,
                Size::new(tokens::layout::DIALOG_WIDTH, tokens::layout::DIALOG_HEIGHT),
            ),
            Fit::Sheet => (
                tokens::layout::DIALOG_SHEET_MARGIN,
                Size::new(f32::INFINITY, f32::INFINITY),
            ),
        };
        Size::new(
            (window.width - 2.0 * margin).min(max.width).max(0.0),
            (window.height - 2.0 * margin).min(max.height).max(0.0),
        )
    }
}

/// `base` with `dialog` over it when there is one. A click on the scrim
/// sends `on_dismiss`. `base` keeps its place in the widget tree whether
/// or not a dialog is up, so its state (focus, scroll) survives.
pub fn dialog_layer<'a, M: Clone + 'a>(
    base: impl Into<Element<'a, M>>,
    dialog: Option<Element<'a, M>>,
    on_dismiss: M,
) -> Element<'a, M> {
    let mut l = super::layers(base);
    if let Some(d) = dialog {
        l = l.modal(d, on_dismiss);
    }
    l.into()
}

/// How far the opening has come, 0 to 1, `since` it began.
pub fn opening(since: Instant, now: Instant) -> f32 {
    progress(since, now, tokens::motion::reduced())
}

fn progress(since: Instant, now: Instant, reduced: bool) -> f32 {
    if reduced {
        return 1.0;
    }
    let t =
        now.saturating_duration_since(since).as_secs_f32() / tokens::motion::DIALOG.as_secs_f32();
    t.clamp(0.0, 1.0)
}

/// The window under an open dialog: drawn as it is, but no input reaches
/// it and operations (focus moves) skip it. Window events still do, so
/// what animates under the scrim keeps animating.
pub(super) struct Inert<'a, M> {
    pub(super) child: Element<'a, M>,
    pub(super) active: bool,
}

impl<M> Widget<M, Theme, Renderer> for Inert<'_, M> {
    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.child.as_widget().size_hint()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.child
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
        if self.active {
            // Nothing under a modal takes focus, but it is still there:
            // where things are and what scrolls stay readable.
            self.child.as_widget_mut().operate(
                &mut tree.children[0],
                layout,
                renderer,
                &mut Unfocusable(operation),
            );
        } else {
            self.child
                .as_widget_mut()
                .operate(&mut tree.children[0], layout, renderer, operation);
        }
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
        let (event_ok, cursor) = if self.active {
            (
                matches!(event, Event::Window(_)),
                mouse::Cursor::Unavailable,
            )
        } else {
            (true, cursor)
        };
        if event_ok {
            self.child.as_widget_mut().update(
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
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.active {
            return mouse::Interaction::None;
        }
        self.child.as_widget().mouse_interaction(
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
        let cursor = if self.active {
            mouse::Cursor::Unavailable
        } else {
            cursor
        };
        self.child.as_widget().draw(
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
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        if self.active {
            return None;
        }
        self.child.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

/// The scrim and the dialog on it: sized by [`Fit`], centred, opening
/// with a fade and scale-in, taking every click (one beside the dialog
/// dismisses it).
pub(super) struct Layer<'a, M> {
    pub(super) child: Element<'a, M>,
    pub(super) on_dismiss: M,
}

#[derive(Default)]
struct Opening {
    since: Option<Instant>,
    now: Option<Instant>,
}

impl<M: Clone> Widget<M, Theme, Renderer> for Layer<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Opening>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Opening::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let window = limits.max();
        let size = Fit::for_width(window.width).size(window);
        let child = self.child.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &layout::Limits::new(Size::ZERO, size),
        );
        let at = Point::new(
            ((window.width - child.size().width) / 2.0).round(),
            ((window.height - child.size().height) / 2.0).round(),
        );
        layout::Node::with_children(window, vec![child.move_to(at)])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(child) = layout.children().next() {
            self.child
                .as_widget_mut()
                .operate(&mut tree.children[0], child, renderer, operation);
        }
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
        let Some(child_layout) = layout.children().next() else {
            return;
        };
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let state = tree.state.downcast_mut::<Opening>();
            let since = *state.since.get_or_insert(*now);
            state.now = Some(*now);
            if opening(since, *now) < 1.0 {
                shell.request_redraw();
            }
        }
        let beside = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_)) | Event::Touch(_)
        ) && cursor.is_over(layout.bounds())
            && !cursor.is_over(child_layout.bounds());
        if beside {
            shell.publish(self.on_dismiss.clone());
            shell.capture_event();
            return;
        }
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event,
            child_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        // Nothing under the scrim hears the mouse.
        if matches!(event, Event::Mouse(_) | Event::Touch(_)) {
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
        let Some(child) = layout.children().next() else {
            return mouse::Interaction::None;
        };
        match self.child.as_widget().mouse_interaction(
            &tree.children[0],
            child,
            cursor,
            viewport,
            renderer,
        ) {
            mouse::Interaction::None => mouse::Interaction::Idle,
            i => i,
        }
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
        let Some(child) = layout.children().next() else {
            return;
        };
        let state = tree.state.downcast_ref::<Opening>();
        let t = match (state.since, state.now) {
            (Some(since), Some(now)) => tokens::motion::ease_out(opening(since, now)),
            // Not yet told the time: drawn settled (a still frame).
            _ => 1.0,
        };
        let colors = &theme.colors;
        renderer.fill_quad(
            Quad {
                bounds: layout.bounds(),
                ..Quad::default()
            },
            colors.scrim.scale_alpha(t),
        );
        let bounds = child.bounds();
        let scale =
            tokens::motion::DIALOG_SCALE_FROM + (1.0 - tokens::motion::DIALOG_SCALE_FROM) * t;
        let center = Vector::new(bounds.center_x(), bounds.center_y());
        let grow = Transformation::translate(center.x, center.y)
            * Transformation::scale(scale)
            * Transformation::translate(-center.x, -center.y);
        renderer.with_layer(*viewport, |renderer| {
            renderer.with_transformation(grow, |renderer| {
                self.child.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child,
                    cursor,
                    viewport,
                );
            });
        });
        // The fade: the dialog's own surface laid over it, thinning to
        // nothing. In a layer of its own, so it covers the scrolling
        // content's layers too.
        if t < 1.0 {
            renderer.with_layer(*viewport, |renderer| {
                renderer.with_transformation(grow, |renderer| {
                    renderer.fill_quad(
                        Quad {
                            bounds,
                            border: border::rounded(tokens::radius::XL),
                            ..Quad::default()
                        },
                        colors.surface_2.scale_alpha(1.0 - t),
                    );
                });
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let child = layout.children().next()?;
        self.child.as_widget_mut().overlay(
            &mut tree.children[0],
            child,
            renderer,
            viewport,
            translation,
        )
    }
}

/// An operation that passes over everything that takes focus or typing.
struct Unfocusable<'a, 'b>(&'a mut (dyn Operation + 'b));

impl Operation for Unfocusable<'_, '_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        self.0.traverse(&mut |op| operate(&mut Unfocusable(op)));
    }

    fn container(&mut self, id: Option<&iced::advanced::widget::Id>, bounds: Rectangle) {
        self.0.container(id, bounds);
    }

    fn scrollable(
        &mut self,
        id: Option<&iced::advanced::widget::Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        self.0
            .scrollable(id, bounds, content_bounds, translation, state);
    }

    fn text(&mut self, id: Option<&iced::advanced::widget::Id>, bounds: Rectangle, text: &str) {
        self.0.text(id, bounds, text);
    }

    fn custom(
        &mut self,
        id: Option<&iced::advanced::widget::Id>,
        bounds: Rectangle,
        state: &mut dyn std::any::Any,
    ) {
        self.0.custom(id, bounds, state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headless::Canvas;
    use iced::advanced::widget::operation::focusable;
    use iced::widget::text_input;

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Section(usize),
        Close,
        Dismiss,
        Typed,
    }

    const WINDOW: Size = Size::new(1280.0, 800.0);
    const UNDER: &str = "under";
    const INSIDE: &str = "inside";

    /// A window with a field, and the dialog (with a field) when `open`.
    fn view<'a>(open: bool) -> Element<'a, Msg> {
        let base = container(text_input("Search", "").id(UNDER).on_input(|_| Msg::Typed))
            .padding(tokens::space::LG);
        let dialog = open.then(|| {
            large_dialog(
                "Settings",
                vec![
                    DialogSection {
                        icon: Icon::Settings,
                        label: "General",
                        on_press: Msg::Section(0),
                    },
                    DialogSection {
                        icon: Icon::Terminal,
                        label: "Terminal",
                        on_press: Msg::Section(1),
                    },
                ],
                0,
                "Saved on this device",
                text_input("Name", "").id(INSIDE).on_input(|_| Msg::Typed),
                Msg::Close,
            )
        });
        dialog_layer(base, dialog, Msg::Dismiss)
    }

    fn dialog_bounds() -> Rectangle {
        let size = Fit::Centred.size(WINDOW);
        Rectangle::new(
            Point::new(
                ((WINDOW.width - size.width) / 2.0).round(),
                ((WINDOW.height - size.height) / 2.0).round(),
            ),
            size,
        )
    }

    #[test]
    fn it_is_its_own_size_centred_and_a_sheet_in_a_narrow_window() {
        let wide = Fit::for_width(1280.0);
        assert_eq!(wide, Fit::Centred);
        assert_eq!(
            wide.size(WINDOW),
            Size::new(tokens::layout::DIALOG_WIDTH, tokens::layout::DIALOG_HEIGHT)
        );
        // A short window: the height gives way, the margin stays.
        let short = wide.size(Size::new(1280.0, 560.0));
        assert_eq!(short.height, 560.0 - 2.0 * tokens::layout::DIALOG_MARGIN);
        let narrow = Fit::for_width(800.0);
        assert_eq!(narrow, Fit::Sheet);
        let sheet = narrow.size(Size::new(800.0, 700.0));
        let m = tokens::layout::DIALOG_SHEET_MARGIN;
        assert_eq!(sheet, Size::new(800.0 - 2.0 * m, 700.0 - 2.0 * m));
    }

    #[test]
    fn a_click_on_the_scrim_dismisses_and_one_inside_does_not() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let mut scene = canvas.scene(WINDOW);
        let d = dialog_bounds();
        assert_eq!(
            scene.click(view(true), Point::new(d.x - 10.0, d.y + 10.0)),
            vec![Msg::Dismiss]
        );
        // Inside, on empty space: nothing.
        let inside = scene.click(
            view(true),
            Point::new(d.x + d.width - 40.0, d.y + d.height - 20.0),
        );
        assert!(!inside.contains(&Msg::Dismiss), "{inside:?}");
        // The field under the scrim hears nothing.
        let under = scene.click(view(true), Point::new(60.0, 40.0));
        assert_eq!(under, vec![Msg::Dismiss]);
    }

    #[test]
    fn its_close_button_and_sections_answer() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let mut scene = canvas.scene(WINDOW);
        let d = dialog_bounds();
        // The close button sits at the top right, inside the padding.
        let close = Point::new(
            d.x + d.width - tokens::space::LG - tokens::control::SM / 2.0,
            d.y + tokens::space::XL + tokens::control::SM / 2.0,
        );
        assert_eq!(scene.click(view(true), close), vec![Msg::Close]);
        // The second section, under the title in the list.
        let found = (0..120)
            .map(|dy| Point::new(d.x + tokens::space::LG + 40.0, d.y + dy as f32 * 2.0))
            .find(|&p| scene.click(view(true), p).contains(&Msg::Section(1)));
        assert!(found.is_some(), "no section row answered");
    }

    #[test]
    fn focus_stays_inside_and_returns_when_it_closes() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let mut scene = canvas.scene(WINDOW);
        // The window's field has the keyboard.
        scene.operate(view(false), focusable::focus::<()>(UNDER.into()));
        assert_eq!(
            scene.operate(view(false), focusable::find_focused()),
            Some(UNDER.into())
        );
        // Open: Tab goes round the dialog's controls (two sections, ×, the
        // field) and never reaches the window's field.
        let total = scene
            .operate(view(true), focusable::count())
            .map_or(0, |c| c.total);
        assert_eq!(total, 4);
        let mut reached = false;
        for _ in 0..2 * total {
            scene.operate(view(true), crate::focus::next::<()>());
            let now = scene.operate(view(true), focusable::find_focused());
            assert_ne!(now, Some(UNDER.into()));
            reached |= now == Some(INSIDE.into());
        }
        assert!(reached, "Tab reaches the dialog's field");
        // Closed: the window's field has it again.
        assert_eq!(
            scene.operate(view(false), focusable::find_focused()),
            Some(UNDER.into())
        );
    }

    #[test]
    fn opening_runs_its_length_unless_motion_is_reduced() {
        let start = Instant::now();
        let half = start + tokens::motion::DIALOG / 2;
        let end = start + tokens::motion::DIALOG;
        assert!((progress(start, half, false) - 0.5).abs() < 1e-3);
        assert_eq!(progress(start, end, false), 1.0);
        assert_eq!(progress(start, end + tokens::motion::DIALOG, false), 1.0);
        assert_eq!(progress(start, start, false), 0.0);
        // Reduced: there at once.
        assert_eq!(progress(start, start, true), 1.0);
    }
}
