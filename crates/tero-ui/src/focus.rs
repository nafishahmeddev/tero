//! Moving the keyboard between fields with Tab, round and round: after
//! the last field comes the first again. Inside an open dialog only the
//! dialog's fields count (the window under it is inert).
use iced::Rectangle;
use iced::Task;
use iced::advanced::widget::Id;
use iced::advanced::widget::operation::focusable::{Count, Focusable, count};
use iced::advanced::widget::operation::{Operation, then};

/// Focus the next field (`forward`) or the one before, wrapping.
pub fn cycle<T: Send + 'static>(forward: bool) -> Task<T> {
    if forward {
        iced::advanced::widget::operate(next())
    } else {
        iced::advanced::widget::operate(previous())
    }
}

/// The operation behind [`cycle`] forward.
pub fn next<T: Send + 'static>() -> impl Operation<T> {
    then(count(), |count| Cycle {
        count,
        current: 0,
        forward: true,
    })
}

/// The operation behind [`cycle`] backward.
pub fn previous<T: Send + 'static>() -> impl Operation<T> {
    then(count(), |count| Cycle {
        count,
        current: 0,
        forward: false,
    })
}

/// Which field of `total` gets the keyboard after `focused`.
fn target(focused: Option<usize>, total: usize, forward: bool) -> usize {
    match (focused, forward) {
        (None, true) => 0,
        (None, false) => total - 1,
        (Some(f), true) => (f + 1) % total,
        (Some(f), false) => (f + total - 1) % total,
    }
}

struct Cycle {
    count: Count,
    current: usize,
    forward: bool,
}

impl<T> Operation<T> for Cycle {
    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if self.count.total == 0 {
            return;
        }
        if self.current == target(self.count.focused, self.count.total, self.forward) {
            state.focus();
        } else if state.is_focused() {
            state.unfocus();
        }
        self.current += 1;
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }
}

#[cfg(test)]
mod tests {
    use super::target;

    #[test]
    fn tab_goes_round() {
        assert_eq!(target(None, 3, true), 0);
        assert_eq!(target(None, 3, false), 2);
        assert_eq!(target(Some(2), 3, true), 0);
        assert_eq!(target(Some(0), 3, false), 2);
        assert_eq!(target(Some(0), 1, true), 0);
    }
}
