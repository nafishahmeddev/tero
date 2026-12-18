use crate::theme::Theme;
use crate::tokens::radius;
use iced::widget::container;
use iced::widget::scrollable::{AutoScroll, Catalog, Rail, Scroller, Status, Style};
use iced::{Background, Color, border};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    /// Thin overlay-style scrollbar.
    #[default]
    Default,
}

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> Self::Class<'a> {
        Class::Default
    }

    fn style(&self, _class: &Class, status: Status) -> Style {
        let c = &self.colors;
        // macOS overlay scrollbars: nothing at rest, a quiet
        // scroller while the pointer is over the content, a stronger one
        // on the bar itself or while dragging.
        #[derive(Clone, Copy)]
        enum Bar {
            Hidden,
            Shown,
            Held,
        }
        let (h, v) = match status {
            Status::Active { .. } => (Bar::Hidden, Bar::Hidden),
            Status::Hovered {
                is_horizontal_scrollbar_hovered: h,
                is_vertical_scrollbar_hovered: v,
                ..
            } => (
                if h { Bar::Held } else { Bar::Shown },
                if v { Bar::Held } else { Bar::Shown },
            ),
            Status::Dragged {
                is_horizontal_scrollbar_dragged: h,
                is_vertical_scrollbar_dragged: v,
                ..
            } => (
                if h { Bar::Held } else { Bar::Shown },
                if v { Bar::Held } else { Bar::Shown },
            ),
        };
        let rail = |bar: Bar| Rail {
            background: None,
            border: border::rounded(radius::FULL),
            scroller: Scroller {
                background: Background::Color(match bar {
                    Bar::Hidden => Color::TRANSPARENT,
                    Bar::Shown => c.border_strong,
                    Bar::Held => c.text_muted,
                }),
                border: border::rounded(radius::FULL),
            },
        };
        Style {
            container: container::Style::default(),
            vertical_rail: rail(v),
            horizontal_rail: rail(h),
            gap: None,
            auto_scroll: AutoScroll {
                background: Background::Color(c.surface_3),
                border: border::rounded(radius::FULL).color(c.border).width(1),
                shadow: Default::default(),
                icon: Color { a: 0.9, ..c.text },
            },
        }
    }
}
