//! The players of a load who walk: each moves once a tick.

use orewyn::model::{Acted, ClientAction, Fed, Input, Movement};
use orewyn::plugin::host::Headless;

use super::{APART, uuid};

/// Every player moves once, to a position that no plugin of [`super::LOADS`] cancels, and
/// too far from the others to see them.
pub fn act(h: &Headless, queues: &mut [Fed], tick: usize) {
    let x = (tick % 1_000) as f64 * 0.01;
    walk(h, queues, |i| [x, 64.0, i as f64 * APART]);
}

/// Every player moves once, and all of them stay in one place, so that each sees every other.
pub fn act_near(h: &Headless, queues: &mut [Fed], tick: usize) {
    let x = (tick % 1_000) as f64 * 0.01;
    walk(h, queues, |i| {
        [x + (i % 16) as f64 * 0.5, 64.0, (i / 16) as f64 * 0.5]
    });
}

/// Each player moves to where `at` says, and the commands of the last tick leave the queues.
fn walk(h: &Headless, queues: &mut [Fed], at: impl Fn(usize) -> [f64; 3]) {
    for (i, queue) in queues.iter_mut().enumerate() {
        let to = Movement {
            position: Some(at(i)),
            rotation: None,
            on_ground: true,
            horizontal_collision: false,
        };
        let action = Acted::new(uuid(i), ClientAction::Move(to)).unwrap();
        let _ = h.link.feed(Input::Acted(action));
        if let Fed::Commands(commands) = queue {
            while commands.try_recv().is_ok() {}
        }
    }
}
