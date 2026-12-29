//! How what clients did splits by world.

use super::Actions;
use crate::kernel::split::{Part, Split, rows};

#[allow(
    clippy::unneeded_field_pattern,
    reason = "a new field must say how it splits"
)]
impl Split for Actions {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            completions,
            pending,
            // Waiting chat stays with the tick thread, which tries it again.
            held_chat: _,
            // What the tick thread alone sets while it takes actions in and applies them.
            arrival: _,
            saying: _,
            drained,
            opens,
            metering: _,
            seq: _,
            ordered,
            slots,
            clicks,
            held,
            ride_held,
        } = self;
        Self {
            completions: completions.split(part),
            held_chat: crate::kernel::chat::Held::default(),
            pending: rows(pending, |queued| part.has(queued.player)),
            arrival: None,
            saying: None,
            // Read by who counts an arrival.
            drained: *drained,
            opens: *opens,
            metering: false,
            seq: 0,
            ordered: ordered.split(part),
            slots: slots.split(part),
            clicks: clicks.split(part),
            held: held.split(part),
            ride_held: ride_held.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            completions,
            pending,
            held_chat,
            arrival: _,
            saying: _,
            drained: _,
            opens: _,
            metering: _,
            seq: _,
            ordered,
            slots,
            clicks,
            held,
            ride_held,
        } = other;
        self.completions.join(completions);
        self.pending.extend(pending);
        self.held_chat.join(held_chat);
        self.ordered.join(ordered);
        self.slots.join(slots);
        self.clicks.join(clicks);
        self.held.join(held);
        self.ride_held.join(ride_held);
    }
}
