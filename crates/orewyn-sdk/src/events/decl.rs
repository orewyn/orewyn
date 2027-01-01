//! What many events declare in the same way.

use super::decisions::{FieldDef, Kind, Rule};

/// Implements `Event` for a variant of `Raised`, and `Cancellable` for one with fields.
macro_rules! event {
    ($($event:ident => $name:literal $(, $fields:expr)?;)*) => {$(
        impl $crate::events::Event for $event {
            const NAME: &'static str = $name;

            fn from_raised(raised: &$crate::events::Raised) -> Option<&Self> {
                match raised {
                    $crate::events::Raised::$event(e) => Some(e),
                    _ => None,
                }
            }
        }

        $(impl $crate::events::Cancellable for $event {
            const FIELDS: &'static [$crate::events::FieldDef] = $fields;
        })?
    )*};
}
pub(super) use event;

/// The field that every event which can be cancelled has.
pub(super) const CANCEL: FieldDef = FieldDef {
    field: "cancel",
    rule: Rule::Veto,
    kinds: &[Kind::Allow, Kind::Cancel],
};

/// The kinds of a value that a plugin replaces.
pub(super) const TEXT: &[Kind] = &[Kind::Override, Kind::Set];

/// The kinds of a number.
pub(super) const NUMBER: &[Kind] = &[Kind::Override, Kind::Set, Kind::Modify];

/// A field that one value wins.
pub(super) const fn value(field: &'static str, kinds: &'static [Kind]) -> FieldDef {
    FieldDef {
        field,
        rule: Rule::Value,
        kinds,
    }
}

/// What a player is told when their text is refused.
pub(super) const REASON: FieldDef = value("reason", TEXT);

/// The fields of an event with typed text that cannot be replaced.
pub(super) const REFUSE_FIELDS: &[FieldDef] = &[CANCEL, REASON];

/// A collection that plugins add to and remove from.
pub(super) const fn set_ops(field: &'static str) -> FieldDef {
    FieldDef {
        field,
        rule: Rule::SetOps,
        kinds: &[Kind::Add, Kind::Remove],
    }
}
