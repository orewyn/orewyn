//! Lines that wait, so that work on several threads at once logs in one order.

use std::cell::RefCell;

type Line = Box<dyn FnOnce() + Send>;

thread_local! {
    static HELD: RefCell<Option<Vec<Line>>> = const { RefCell::new(None) };
}

/// The lines that [`held`] kept back, in the order in which they were written.
pub struct Held(Vec<Line>);

impl Held {
    /// Writes the lines, in the span of the caller.
    ///
    /// ponytail: a line does not keep the span that it was written in, because a span that
    /// is kept open here would end late in a trace. Upgrade path: keep the span's context.
    pub fn write(self) {
        for line in self.0 {
            line();
        }
    }
}

/// Writes a line with `write`: now, or inside [`held`], with the lines that it keeps back.
pub fn in_turn(write: impl FnOnce() + Send + 'static) {
    let now = HELD.with_borrow_mut(|held| match held {
        Some(lines) => {
            lines.push(Box::new(write));
            None
        }
        None => Some(write),
    });
    if let Some(write) = now {
        write();
    }
}

/// Runs `work` and keeps back what it writes with [`in_turn`] on this thread.
pub fn held<T>(work: impl FnOnce() -> T) -> (T, Held) {
    let outer = HELD.replace(Some(Vec::new()));
    let result = work();
    let lines = HELD.replace(outer).unwrap_or_default();
    (result, Held(lines))
}
