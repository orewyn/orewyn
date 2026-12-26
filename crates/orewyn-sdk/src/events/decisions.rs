//! Decision kinds, merge rules and the values a decision carries.

use alloc::string::String;
use alloc::vec::Vec;

use super::status::SampleEntry;
use crate::handles::PlayerHandle;
use crate::text::Text;

/// How the host merges the decisions of many plugins on one field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Any Cancel wins.
    Veto,
    /// One value wins by band and rank.
    Value,
    /// Adds and removes combine.
    SetOps,
    /// Steps run in order.
    Pipeline,
}

/// The kinds of decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Admin band only: overrules a Cancel.
    Allow,
    /// Stops the event.
    Cancel,
    /// Sets a value at a higher rank than Set.
    Override,
    /// Sets a value.
    Set,
    /// Changes a number.
    Modify,
    /// Adds an element to a collection.
    Add,
    /// Removes an element from a collection.
    Remove,
    /// A step of a text pipeline.
    Transform,
}

/// A change of a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Modifier {
    /// Adds a number.
    Plus(f64),
    /// Multiplies by a number.
    Times(f64),
    /// Limits to a range.
    Clamp {
        /// The least value.
        low: f64,
        /// The greatest value.
        high: f64,
    },
}

/// One step of a text pipeline.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Puts a text before.
    Prefix(Text),
    /// Puts a text after.
    Suffix(Text),
    /// Colours the text.
    Color(String),
    /// Replaces the text.
    Replace(Text),
}

/// The value of a field.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A text.
    Text(Text),
    /// A string.
    Str(String),
    /// A whole number.
    Int(i64),
    /// Bytes, such as an icon.
    Bytes(Vec<u8>),
    /// A line of the hover list.
    Entry(SampleEntry),
    /// A player.
    Player(PlayerHandle),
    /// A flag with no value.
    Flag,
    /// Lines of text, such as the pages of a book.
    Strings(Vec<String>),
}

/// What a decision does.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// See [`Kind::Allow`].
    Allow,
    /// See [`Kind::Cancel`].
    Cancel,
    /// See [`Kind::Override`].
    Override(Value),
    /// See [`Kind::Set`].
    Set(Value),
    /// See [`Kind::Modify`].
    Modify(Modifier),
    /// See [`Kind::Add`].
    Add(Value),
    /// See [`Kind::Remove`].
    Remove(Value),
    /// See [`Kind::Transform`].
    Transform(Step),
}

impl Op {
    /// The kind of this decision.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Allow => Kind::Allow,
            Self::Cancel => Kind::Cancel,
            Self::Override(_) => Kind::Override,
            Self::Set(_) => Kind::Set,
            Self::Modify(_) => Kind::Modify,
            Self::Add(_) => Kind::Add,
            Self::Remove(_) => Kind::Remove,
            Self::Transform(_) => Kind::Transform,
        }
    }
}

/// One field of an event: its merge rule and the kinds that it accepts.
/// The tables come from the sidecar files in `wit/`; a test in
/// `orewyn::test` compares them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldDef {
    /// The field, such as `motd`.
    pub field: &'static str,
    /// The merge rule.
    pub rule: Rule,
    /// The accepted kinds.
    pub kinds: &'static [Kind],
}

impl FieldDef {
    /// Whether the field accepts a kind.
    #[must_use]
    pub fn accepts(&self, kind: Kind) -> bool {
        self.kinds.contains(&kind)
    }
}

/// Defines one method of a decision builder. The field table of the event
/// is checked against it in debug builds.
macro_rules! decide_fn {
    ($(#[$m:meta])* $name:ident, $fields:expr, $field:literal, value $kind:ident($arg:ty) => $wrap:expr) => {
        $(#[$m])*
        #[must_use]
        pub fn $name(self, v: $arg) -> Self {
            self.add_op($fields, $field, $crate::events::Op::$kind(($wrap)(v)))
        }
    };
    ($(#[$m:meta])* $name:ident, $fields:expr, $field:literal, into $kind:ident($arg:ty) => $variant:path) => {
        $(#[$m])*
        #[must_use]
        pub fn $name(self, v: $arg) -> Self {
            self.add_op($fields, $field, $crate::events::Op::$kind($variant(v.into())))
        }
    };
    ($(#[$m:meta])* $name:ident, $fields:expr, $field:literal, $kind:ident($arg:ty)) => {
        $(#[$m])*
        #[must_use]
        pub fn $name(self, v: $arg) -> Self {
            self.add_op($fields, $field, $crate::events::Op::$kind(v))
        }
    };
    ($(#[$m:meta])* $name:ident, $fields:expr, $field:literal, $kind:ident) => {
        $(#[$m])*
        #[must_use]
        pub fn $name(self) -> Self {
            self.add_op($fields, $field, $crate::events::Op::$kind)
        }
    };
}
pub(crate) use decide_fn;

impl<E> super::Decisions<E> {
    /// Adds a decision after checking it against the field table.
    pub(crate) fn add_op(self, fields: &[FieldDef], field: &'static str, op: Op) -> Self {
        let ok = fields
            .iter()
            .find(|f| f.field == field)
            .is_some_and(|f| f.accepts(op.kind()));
        debug_assert!(ok, "the field `{field}` does not accept {:?}", op.kind());
        self.push(field, op)
    }
}

/// A blow that is about to land, on a player or on a mob. One set of methods serves both,
/// so that `Decisions::new()` takes its event from the handler's signature.
pub trait Hit: Cancellable {}

/// Something that leaves drops and experience: a broken block or a dead mob.
pub trait Leaves: Cancellable {}

/// An event that a plugin can cancel. One pair of methods serves every such
/// event, so that `Decisions::new().cancel()` takes its event from the
/// handler's return type.
pub trait Cancellable: super::Event {
    /// The fields of the event, with its `cancel` field.
    const FIELDS: &'static [FieldDef];
}

impl<E: Cancellable> super::Decisions<E> {
    /// Stops the event: the login is refused, or the move is undone and the
    /// client set back. Any Cancel wins, unless an admin allows it.
    #[must_use]
    pub fn cancel(self) -> Self {
        self.add_op(E::FIELDS, "cancel", Op::Cancel)
    }

    /// Allows the event against a Cancel. Only the admin band may.
    #[must_use]
    pub fn allow(self) -> Self {
        self.add_op(E::FIELDS, "cancel", Op::Allow)
    }
}
