//! The predicates over lists, and what their elements must be.

use crate::protocol::Nbt;
use crate::protocol::generated::types::{AttributeOperation, EquipmentSlotGroup, FireworkShape};

use super::super::super::form::Stored;
use super::super::super::registries::Registries;
use super::super::super::values::entries;
use super::super::Shape::{self, Check, Fields, Identifier, Number, Set};
use super::super::number;
use super::super::text::COMPONENT;
use super::{INTS, bounds, int_bounds, item};

/// Bounds of decimal numbers.
fn double_bounds(nbt: &Nbt, _: &Registries) -> bool {
    bounds(nbt, number)
}

/// Whether the value names one of `T`.
fn known<T: Stored>(nbt: &Nbt, regs: &Registries) -> bool {
    T::load(nbt, regs).is_some()
}

/// `{contains, count, size}` over elements that pass `element`.
fn collection(nbt: &Nbt, regs: &Registries, element: fn(&Nbt, &Registries) -> bool) -> bool {
    let Some(collection) = nbt.as_compound() else {
        return false;
    };
    let each = |list: &Nbt, passes: &dyn Fn(&Nbt) -> bool| {
        entries(list).is_some_and(|l| l.iter().all(passes))
    };
    let counted = |entry: &Nbt| {
        entry.as_compound().is_some_and(|c| {
            c.get("test").is_some_and(|test| element(test, regs))
                && c.get("count").is_some_and(|count| int_bounds(count, regs))
        })
    };
    collection
        .get("contains")
        .is_none_or(|l| each(l, &|e| element(e, regs)))
        && collection.get("count").is_none_or(|l| each(l, &counted))
        && collection
            .get("size")
            .is_none_or(|size| int_bounds(size, regs))
}

pub(super) fn items(nbt: &Nbt, regs: &Registries) -> bool {
    collection(nbt, regs, item)
}

pub(super) fn explosion(nbt: &Nbt, regs: &Registries) -> bool {
    const EXPLOSION: Shape = Fields(&[
        ("shape", false, Check(known::<FireworkShape>)),
        ("has_twinkle", false, Number),
        ("has_trail", false, Number),
    ]);
    EXPLOSION.passes(nbt, regs)
}

pub(super) fn explosions(nbt: &Nbt, regs: &Registries) -> bool {
    collection(nbt, regs, explosion)
}

pub(super) fn pages(nbt: &Nbt, regs: &Registries) -> bool {
    collection(nbt, regs, |page, _| page.as_str().is_some())
}

/// Pages of text components.
pub(super) fn texts(nbt: &Nbt, regs: &Registries) -> bool {
    collection(nbt, regs, |page, regs| COMPONENT.passes(page, regs))
}

fn modifier(nbt: &Nbt, regs: &Registries) -> bool {
    const MODIFIER: Shape = Fields(&[
        ("attribute", false, Set("attribute")),
        ("id", false, Identifier),
        ("amount", false, Check(double_bounds)),
        ("operation", false, Check(known::<AttributeOperation>)),
        ("slot", false, Check(known::<EquipmentSlotGroup>)),
    ]);
    MODIFIER.passes(nbt, regs)
}

pub(super) fn modifiers(nbt: &Nbt, regs: &Registries) -> bool {
    collection(nbt, regs, modifier)
}

/// Effects by name, each with bounds on its level and time.
pub(super) fn effects(nbt: &Nbt, regs: &Registries) -> bool {
    const EFFECT: Shape = Fields(&[
        ("amplifier", false, INTS),
        ("duration", false, INTS),
        ("ambient", false, Number),
        ("visible", false, Number),
    ]);
    nbt.as_compound().is_some_and(|c| {
        c.iter().all(|(name, effect)| {
            regs.id("mob_effect", name).is_some() && EFFECT.passes(effect, regs)
        })
    })
}
