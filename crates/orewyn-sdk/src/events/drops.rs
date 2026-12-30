//! The decisions that more than one event takes: on what drops, on experience and on a death.
//! One method for each, so that `Decisions::new()` takes its event from the handler's return
//! type.

use alloc::format;
use alloc::string::String;

use super::decisions::{Cancellable, Op};
use super::{BlockDrop, Decisions, Value};

/// An event whose `drops` a plugin can add to and take from.
pub trait Droppable: Cancellable {}

/// An event whose `experience` a plugin can set.
pub trait Experienced: Cancellable {}

// The element of a set of drops, as the host reads it.
pub(super) fn element(d: &BlockDrop) -> String {
    format!("{} {}", d.item, d.count)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "a plugin hands over the drop that it decided on"
)]
impl<E: Droppable> Decisions<E> {
    /// Drops these items too. An item that drops already is one entry with the event's
    /// count, so add a different count, or remove that entry first.
    #[must_use]
    pub fn add_drop(self, d: BlockDrop) -> Self {
        let value = Value::Str(element(&d));
        self.add_op(E::FIELDS, "drops", Op::Add(value))
    }

    /// Does not drop one of the event's entries, given as the event has it.
    #[must_use]
    pub fn remove_drop(self, d: BlockDrop) -> Self {
        let value = Value::Str(element(&d));
        self.add_op(E::FIELDS, "drops", Op::Remove(value))
    }
}

impl<E: Experienced> Decisions<E> {
    /// Makes the event give this many experience points.
    #[must_use]
    pub fn set_experience(self, points: u32) -> Self {
        let value = Value::Int(i64::from(points));
        self.add_op(E::FIELDS, "experience", Op::Set(value))
    }
}

/// An event of a death, whose cancel a plugin can shape.
pub trait Savable: Cancellable {}

impl<E: Savable> Decisions<E> {
    /// Sets the health that is left after a cancel, at most the maximum. Without a
    /// decision the health is full.
    #[must_use]
    #[expect(clippy::cast_possible_truncation, reason = "bounded game numbers")]
    pub fn set_health(self, health: f32) -> Self {
        // The event carries thousandths.
        let value = Value::Int((f64::from(health) * 1000.0) as i64);
        self.add_op(E::FIELDS, "health", Op::Set(value))
    }

    /// Shows the totem animation of the item with this ID after a cancel. A player who is
    /// saved sees the item. Those near see and hear the totem.
    #[must_use]
    pub fn set_totem(self, item: impl Into<String>) -> Self {
        self.add_op(E::FIELDS, "totem", Op::Set(Value::Str(item.into())))
    }
}
