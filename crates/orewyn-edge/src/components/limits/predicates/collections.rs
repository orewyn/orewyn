//! The predicates over lists, and what their elements must be.

use crate::protocol::Nbt;

use super::super::super::registries::Registries;
use super::super::super::values::entries;
use super::super::Shape::{self, Check, Fields, Identifier, Number, Set};
use super::super::number;
use super::{INTS, int_bounds, item};

/// Bounds of decimal numbers.
fn double_bounds(nbt: &Nbt, _: &Registries) -> bool {
    let Some(range) = nbt.as_compound() else {
        return number(nbt).is_some();
    };
    let end = |key| range.get(key).map(number);
    match (end("min"), end("max")) {
        (Some(None), _) | (_, Some(None)) => false,
        (Some(min), Some(max)) => min <= max,
        _ => true,
    }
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
        ("shape", false, Check(shape_name)),
        ("has_twinkle", false, Number),
        ("has_trail", false, Number),
    ]);
    EXPLOSION.passes(nbt, regs)
}

fn shape_name(nbt: &Nbt, _: &Registries) -> bool {
    matches!(
        nbt.as_str(),
        Some("small_ball" | "large_ball" | "star" | "creeper" | "burst")
    )
}

pub(super) fn explosions(nbt: &Nbt, regs: &Registries) -> bool {
    collection(nbt, regs, explosion)
}

pub(super) fn pages(nbt: &Nbt, regs: &Registries) -> bool {
    collection(nbt, regs, |page, _| page.as_str().is_some())
}

/// Pages of text components, which are text, a compound or a list.
pub(super) fn texts(nbt: &Nbt, regs: &Registries) -> bool {
    collection(nbt, regs, |page, _| {
        page.as_str().is_some() || page.as_compound().is_some() || entries(page).is_some()
    })
}

fn modifier(nbt: &Nbt, regs: &Registries) -> bool {
    const MODIFIER: Shape = Fields(&[
        ("attribute", false, Set("attribute")),
        ("id", false, Identifier),
        ("amount", false, Check(double_bounds)),
        ("operation", false, Check(operation)),
        ("slot", false, Check(slot_group)),
    ]);
    MODIFIER.passes(nbt, regs)
}

fn operation(nbt: &Nbt, _: &Registries) -> bool {
    matches!(
        nbt.as_str(),
        Some("add_value" | "add_multiplied_base" | "add_multiplied_total")
    )
}

fn slot_group(nbt: &Nbt, _: &Registries) -> bool {
    matches!(
        nbt.as_str(),
        Some(
            "any"
                | "mainhand"
                | "offhand"
                | "hand"
                | "feet"
                | "legs"
                | "chest"
                | "head"
                | "armor"
                | "body"
                | "saddle"
        )
    )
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
