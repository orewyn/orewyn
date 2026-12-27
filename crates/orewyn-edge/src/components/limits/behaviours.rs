//! What an item does: dispensing, consuming and the debug stick.

use crate::protocol::Nbt;

use super::super::registries::Registries;
use super::Shape::{self, Check, Entry, Fields, Identifier, List, Number, Within};
use super::{POSITIVE, number};

/// The property that a debug stick changes, for each block: one that the block has.
pub(super) fn debug_stick_state(nbt: &Nbt, regs: &Registries) -> bool {
    nbt.as_compound().is_some_and(|c| {
        c.iter().all(|(block, property)| {
            property
                .as_str()
                .is_some_and(|property| regs.has_property(block, property))
        })
    })
}

/// One behaviour set by name, or a list of behaviours.
pub(super) fn dispense(nbt: &Nbt, regs: &Registries) -> bool {
    const LIST: Shape = List(&Check(behaviour));
    match nbt {
        Nbt::String(_) => Entry("dispense_behavior").passes(nbt, regs),
        _ => LIST.passes(nbt, regs),
    }
}

/// The type names a behaviour; two types have fields.
fn behaviour(nbt: &Nbt, regs: &Registries) -> bool {
    const PROJECTILE: Shape = Fields(&[
        ("offset", true, Check(vector)),
        ("scale", true, Number),
        ("uncertainty", true, Within(0.0, 128.0)),
        ("power", true, Within(0.0, 128.0)),
        (
            "sound",
            false,
            Fields(&[
                ("sound", true, Check(sound)),
                ("volume", true, Check(float_provider)),
                ("pitch", true, Check(float_provider)),
            ]),
        ),
    ]);
    const TRANSFORM: Shape = Fields(&[("transformer", true, Entry("block_transformer"))]);
    let kind = nbt
        .as_compound()
        .and_then(|c| c.get("type").and_then(Nbt::as_str));
    let Some(kind) = kind.filter(|k| regs.id("dispense_behavior_type", k).is_some()) else {
        return false;
    };
    match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "shoot_projectile" => PROJECTILE.passes(nbt, regs),
        "transform_block" => TRANSFORM.passes(nbt, regs),
        _ => true,
    }
}

fn vector(nbt: &Nbt, regs: &Registries) -> bool {
    const NUMBERS: Shape = List(&Number);
    NUMBERS.passes(nbt, regs)
        && super::super::values::entries(nbt).is_some_and(|list| list.len() == 3)
}

/// A sound by name, or one written out.
fn sound(nbt: &Nbt, regs: &Registries) -> bool {
    const INLINE: Shape = Fields(&[("sound_id", true, Identifier)]);
    Entry("sound_event").passes(nbt, regs) || INLINE.passes(nbt, regs)
}

/// A number, or a random one of a type whose bounds are in order.
fn float_provider(nbt: &Nbt, _: &Registries) -> bool {
    let Some(provider) = nbt.as_compound() else {
        return number(nbt).is_some();
    };
    let field = |key| provider.get(key).and_then(number);
    let kind = provider.get("type").and_then(Nbt::as_str).unwrap_or("");
    match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "constant" => field("value").is_some(),
        "uniform" => field("min_inclusive")
            .zip(field("max_exclusive"))
            .is_some_and(|(min, max)| min < max),
        "clamped_normal" => {
            field("mean").is_some()
                && field("deviation").is_some()
                && field("min").zip(field("max")).is_some_and(|(a, b)| a <= b)
        }
        "trapezoid" => field("min")
            .zip(field("max"))
            .zip(field("plateau"))
            .is_some_and(|((min, max), plateau)| min <= max && plateau <= max - min),
        _ => false,
    }
}

/// What eating or dying with an item does.
pub(super) fn effect(nbt: &Nbt, regs: &Registries) -> bool {
    const CHANCE: Shape = Fields(&[("probability", false, Within(0.0, 1.0))]);
    const TELEPORT: Shape = Fields(&[("diameter", false, POSITIVE)]);
    let kind = nbt
        .as_compound()
        .and_then(|c| c.get("type").and_then(Nbt::as_str))
        .unwrap_or("");
    match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "apply_effects" => CHANCE.passes(nbt, regs),
        "teleport_randomly" => TELEPORT.passes(nbt, regs),
        _ => true,
    }
}
