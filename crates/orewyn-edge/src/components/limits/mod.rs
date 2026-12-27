//! What vanilla's save codecs ask of a component beyond its shape in packets
//! ([ADR-0720](../../../../../docs/adr/ADR-0720-item-values-are-checked-like-vanillas-save-codecs.md)).
//! A client disconnects, or the vanilla server refuses the stack, on a value that breaks one.

mod behaviours;
mod components;
mod predicates;
mod text;

use crate::protocol::{Identifier, Nbt, NbtCompound};

use super::form::{Form, Stored};
use super::refs::Set;
use super::registries::Registries;
use super::values::entries;

pub(super) use components::allows;

/// What a saved value must be.
#[derive(Clone, Copy)]
pub(super) enum Shape {
    /// Any number; vanilla reads a flag from one too.
    Number,
    /// A number from the first to the second.
    Within(f64, f64),
    Text,
    Identifier,
    Compound,
    /// An entry of a registry, by name.
    Entry(&'static str),
    /// `#tag`, one name or a list of names.
    Set(&'static str),
    /// A compound whose listed fields pass; the flag marks one that must be there.
    Fields(&'static [(&'static str, bool, Shape)]),
    /// A list whose every element passes.
    List(&'static Shape),
    /// A compound whose every value passes.
    Values(&'static Shape),
    Check(fn(&Nbt, &Registries) -> bool),
}

impl Shape {
    pub(super) fn passes(&self, nbt: &Nbt, regs: &Registries) -> bool {
        match *self {
            Self::Number => number(nbt).is_some(),
            Self::Within(least, most) => number(nbt).is_some_and(|n| n >= least && n <= most),
            Self::Text => nbt.as_str().is_some(),
            Self::Identifier => nbt.as_str().is_some_and(|s| Identifier::new(s).is_ok()),
            Self::Compound => nbt.as_compound().is_some(),
            Self::Entry(registry) => nbt.as_str().is_some_and(|s| regs.id(registry, s).is_some()),
            Self::Set(registry) => Set(registry).load(nbt, regs).is_some(),
            Self::Fields(fields) => nbt
                .as_compound()
                .is_some_and(|c| fields_pass(c, fields, regs)),
            Self::List(element) => {
                entries(nbt).is_some_and(|list| list.iter().all(|e| element.passes(e, regs)))
            }
            Self::Values(value) => nbt
                .as_compound()
                .is_some_and(|c| c.iter().all(|(_, v)| value.passes(v, regs))),
            Self::Check(check) => check(nbt, regs),
        }
    }
}

fn fields_pass(compound: &NbtCompound, fields: &[(&str, bool, Shape)], regs: &Registries) -> bool {
    fields.iter().all(|(key, required, shape)| {
        compound
            .get(key)
            .map_or(!required, |value| shape.passes(value, regs))
    })
}

#[allow(
    clippy::cast_precision_loss,
    reason = "no limit is near the precision that a long loses"
)]
fn number(nbt: &Nbt) -> Option<f64> {
    match *nbt {
        Nbt::Byte(n) => Some(n.into()),
        Nbt::Short(n) => Some(n.into()),
        Nbt::Int(n) => Some(n.into()),
        Nbt::Long(n) => Some(n as f64),
        Nbt::Float(n) => Some(n.into()),
        Nbt::Double(n) => Some(n),
        _ => None,
    }
}

/// A whole number.
fn whole(nbt: &Nbt, regs: &Registries) -> Option<i32> {
    i32::load(nbt, regs)
}

const NOT_NEGATIVE: Shape = Shape::Within(0.0, f64::MAX);
const POSITIVE: Shape = Shape::Within(f64::MIN_POSITIVE, f64::MAX);
