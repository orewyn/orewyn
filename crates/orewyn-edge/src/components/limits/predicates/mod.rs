//! Vanilla's item predicate, which `lock` has and the block predicates of adventure mode
//! share.

use crate::protocol::Nbt;

mod collections;

use super::super::registries::Registries;
use super::super::table;
use super::super::values::entries;
use super::Shape::{self, Check, Compound, Fields, List, Number, Set, Text};
use super::whole;
use collections::{effects, explosion, explosions, items, modifiers, pages, texts};

/// A whole number or `{min, max}` with the bounds in order.
const INTS: Shape = Check(int_bounds);

/// What the components of an item are, and what they are like.
const MATCHERS: [(&str, bool, Shape); 2] = [
    ("components", false, Check(exact)),
    ("predicates", false, Check(partial)),
];

/// The item that opens a locked container.
pub(super) fn item(nbt: &Nbt, regs: &Registries) -> bool {
    const PREDICATE: Shape = Fields(&[
        ("items", false, Set("item")),
        ("count", false, INTS),
        MATCHERS[0],
        MATCHERS[1],
    ]);
    PREDICATE.passes(nbt, regs)
}

/// One block predicate, or a list that is not empty.
pub(super) fn adventure(nbt: &Nbt, regs: &Registries) -> bool {
    const BLOCK: Shape = Fields(&[
        ("blocks", false, Set("block")),
        // The load of a block predicate loads its components, so only the names are left.
        ("components", false, Check(saved)),
        MATCHERS[1],
    ]);
    match entries(nbt) {
        Some(list) => !list.is_empty() && list.iter().all(|b| BLOCK.passes(b, regs)),
        None => BLOCK.passes(nbt, regs),
    }
}

/// Components that are saved, each with a value that loads: the rest has no codec that
/// vanilla could read it with. Each value is checked once, because a second look at every
/// level of nested predicates takes time that doubles with each level.
fn exact(nbt: &Nbt, regs: &Registries) -> bool {
    nbt.as_compound().is_some_and(|c| {
        c.iter().all(|(name, value)| match name {
            // Sent as it is stored, so the check is all there is to loading it.
            "minecraft:lock" => item(value, regs),
            _ => !table::NEVER_SAVED.contains(&name) && table::load(name, value, regs).is_some(),
        })
    })
}

/// A compound that names no component which is never saved.
fn saved(nbt: &Nbt, _: &Registries) -> bool {
    nbt.as_compound().is_some_and(|c| {
        c.iter()
            .all(|(name, _)| !table::NEVER_SAVED.contains(&name))
    })
}

/// A predicate by the name of its type, or a component whose presence is enough.
fn partial(nbt: &Nbt, regs: &Registries) -> bool {
    nbt.as_compound().is_some_and(|c| {
        c.iter().all(|(name, value)| {
            if regs.id("data_component_predicate_type", name).is_some() {
                let name = name.strip_prefix("minecraft:").unwrap_or(name);
                typed(name).is_some_and(|shape| shape.passes(value, regs))
            } else {
                regs.id("data_component_type", name).is_some() && Compound.passes(value, regs)
            }
        })
    })
}

fn typed(name: &str) -> Option<Shape> {
    Some(match name {
        "damage" => Fields(&[("durability", false, INTS), ("damage", false, INTS)]),
        "enchantments" | "stored_enchantments" => List(&Fields(&[
            ("enchantments", false, Set("enchantment")),
            ("levels", false, INTS),
        ])),
        "potion_contents" => Fields(&[
            ("potions", false, Set("potion")),
            ("effects", false, Check(effects)),
        ]),
        "custom_data" => Check(data),
        "container" | "bundle_contents" => Fields(&[("items", false, Check(items))]),
        "firework_explosion" => Check(explosion),
        "fireworks" => Fields(&[
            ("explosions", false, Check(explosions)),
            ("flight_duration", false, INTS),
        ]),
        "writable_book_content" => Fields(&[("pages", false, Check(pages))]),
        _ => return other(name),
    })
}

fn other(name: &str) -> Option<Shape> {
    Some(match name {
        "written_book_content" => Fields(&[
            ("pages", false, Check(texts)),
            ("author", false, Text),
            ("title", false, Text),
            ("generation", false, INTS),
            ("resolved", false, Number),
        ]),
        "attribute_modifiers" => Fields(&[("modifiers", false, Check(modifiers))]),
        "trim" => Fields(&[
            ("material", false, Set("trim_material")),
            ("pattern", false, Set("trim_pattern")),
        ]),
        "jukebox_playable" => Fields(&[("song", false, Set("jukebox_song"))]),
        "villager/variant" => Set("villager_type"),
        _ => return None,
    })
}

fn int_bounds(nbt: &Nbt, _: &Registries) -> bool {
    bounds(nbt, whole)
}

/// A value that `read` takes, or `{min, max}` of such values with the bounds in order.
fn bounds<T: PartialOrd>(nbt: &Nbt, read: fn(&Nbt) -> Option<T>) -> bool {
    let Some(range) = nbt.as_compound() else {
        return read(nbt).is_some();
    };
    let end = |key| range.get(key).map(read);
    match (end("min"), end("max")) {
        (Some(None), _) | (_, Some(None)) => false,
        (Some(min), Some(max)) => min <= max,
        _ => true,
    }
}

/// NBT to match: text that reads as a compound, or a compound.
fn data(nbt: &Nbt, _: &Registries) -> bool {
    match nbt {
        Nbt::String(text) => crate::protocol::snbt::parse(text).is_ok(),
        _ => nbt.as_compound().is_some(),
    }
}
