//! Advancement conditions, compiled to a small tree with three-valued results.
//!
//! A part that Orewyn cannot check yet is never silently true or false: it is
//! [`Verdict::Unknown`], and the catalogue lists it.

mod block;
mod compile;
mod component;
mod condition;
mod entity;
mod eval;
mod item;
mod keys;
mod verdict;

use std::collections::BTreeSet;

use serde_json::Value;

use crate::vanilla::progress::Id;

pub(crate) use compile::{Compiler, field};
pub use component::ComponentTest;
pub use verdict::{External, NoExternal, Verdict};

/// A compiled condition.
#[derive(Debug)]
pub enum Pred {
    /// Every part holds.
    All(Vec<Pred>),
    /// Some part holds.
    Any(Vec<Pred>),
    /// The part does not hold.
    Not(Box<Pred>),
    /// The part holds for a record field; a missing field is undecided.
    Field(Box<str>, Box<Pred>),
    /// The part holds for a record field; a missing field is false.
    Key(Box<str>, Box<Pred>),
    /// The fact is one of these identifiers.
    Is(BTreeSet<Id>),
    /// The fact is a list that holds one of these identifiers.
    Holds(BTreeSet<Id>),
    /// The fact is this text.
    Text(Box<str>),
    /// The fact is this flag.
    Bool(bool),
    /// The fact is a number within the bounds.
    Range {
        /// The least value, inclusive.
        min: Option<f64>,
        /// The greatest value, inclusive.
        max: Option<f64>,
    },
    /// The fact is a stored item component that passes.
    Component(ComponentTest),
    /// Each part matches an entry of a list; `distinct` takes a different one for each.
    Each {
        /// The parts.
        parts: Vec<Pred>,
        /// Whether one entry may satisfy only one part.
        distinct: bool,
    },
    /// The inventory rule, on the whole event: one item predicate is checked
    /// against the changed stack, several against the whole inventory.
    Inventory(Vec<Pred>),
    /// A part Orewyn cannot check; [`External`] may.
    Unsupported {
        /// Where it was, such as `item.predicates.minecraft:enchantments`.
        part: Box<str>,
        /// Its JSON.
        raw: Value,
    },
}
