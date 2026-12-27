//! What a component says: text, a translation, a selector and so on.

use crate::model::{NbtPath, selector};
use crate::protocol::Nbt;

use super::super::super::registries::Registries;
use super::super::super::table;
use super::super::super::values::unwrapped;
use super::super::Shape::{self, Check, Fields, Identifier, Number, Text};
use super::{COMPONENT, component, dispatch};

const KINDS: [(&str, Shape); 7] = [
    ("text", Fields(&[("text", true, Text)])),
    (
        "translatable",
        Fields(&[("translate", true, Text), ("with", false, Check(arguments))]),
    ),
    ("keybind", Fields(&[("keybind", true, Text)])),
    (
        "score",
        Fields(&[(
            "score",
            true,
            Fields(&[("name", true, Text), ("objective", true, Text)]),
        )]),
    ),
    (
        "selector",
        Fields(&[
            ("selector", true, Check(entity_selector)),
            ("separator", false, COMPONENT),
        ]),
    ),
    ("nbt", Check(data)),
    ("object", Check(object)),
];

const SOURCES: [(&str, Shape); 3] = [
    (
        "entity",
        Fields(&[("entity", true, Check(entity_selector))]),
    ),
    ("block", Fields(&[("block", true, Check(block_position))])),
    ("storage", Fields(&[("storage", true, Identifier)])),
];

const OBJECTS: [(&str, Shape); 2] = [
    (
        "atlas",
        Fields(&[("sprite", true, Identifier), ("atlas", false, Identifier)]),
    ),
    (
        "player",
        Fields(&[("player", true, Check(profile)), ("hat", false, Number)]),
    ),
];

pub(super) fn fits(nbt: &Nbt, regs: &Registries) -> bool {
    dispatch(nbt, "type", &KINDS, regs)
}

/// The arguments of a translation: numbers, strings and components.
fn arguments(nbt: &Nbt, regs: &Registries) -> bool {
    match nbt {
        Nbt::IntArray(_) | Nbt::ByteArray(_) | Nbt::LongArray(_) => true,
        Nbt::List(list) => list
            .items()
            .iter()
            .map(unwrapped)
            .all(|argument| Number.passes(argument, regs) || component(argument, regs)),
        _ => false,
    }
}

fn entity_selector(nbt: &Nbt, regs: &Registries) -> bool {
    let known = |name: &str| regs.id("entity_type", name).is_some();
    nbt.as_str()
        .is_some_and(|word| selector::readable(word, &known))
}

/// A value read from an entity, a block or a storage.
fn data(nbt: &Nbt, regs: &Registries) -> bool {
    const PATH: Shape = Fields(&[("nbt", true, Check(path))]);
    let Some(c) = nbt.as_compound() else {
        return false;
    };
    // A flag or a separator of the wrong type is read as left out.
    let set = |key| {
        c.get(key)
            .is_some_and(|v| Number.passes(v, regs) && !zero(v))
    };
    PATH.passes(nbt, regs)
        && !(set("interpret") && set("plain"))
        && dispatch(nbt, "source", &SOURCES, regs)
}

fn zero(nbt: &Nbt) -> bool {
    matches!(
        nbt,
        Nbt::Byte(0) | Nbt::Short(0) | Nbt::Int(0) | Nbt::Long(0)
    )
}

fn path(nbt: &Nbt, _: &Registries) -> bool {
    nbt.as_str()
        .is_some_and(|p| // Vanilla reads one dot at the end.
        {
            let p = p.strip_suffix('.').unwrap_or(p);
            !p.is_empty() && NbtPath::parse(p).is_ok()
        })
}

/// `x y z`: whole numbers or `~` offsets, or three `^` offsets.
fn block_position(nbt: &Nbt, _: &Registries) -> bool {
    let digits = |s: &str| {
        s.chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
    };
    let number = |s: &str| s.is_empty() || digits(s) && s.parse::<f64>().is_ok_and(f64::is_finite);
    let world = |s: &str| match s.strip_prefix('~') {
        Some(offset) => number(offset),
        None => digits(s) && s.parse::<i32>().is_ok(),
    };
    let local = |s: &str| s.strip_prefix('^').is_some_and(number);
    nbt.as_str().is_some_and(|text| {
        let parts: Vec<&str> = text.split(' ').collect();
        parts.len() == 3 && (parts.iter().all(|p| world(p)) || parts.iter().all(|p| local(p)))
    })
}

/// A sprite of an atlas or a player's head, with a text for where it cannot be drawn.
fn object(nbt: &Nbt, regs: &Registries) -> bool {
    const FALLBACK: Shape = Fields(&[("fallback", false, COMPONENT)]);
    FALLBACK.passes(nbt, regs) && dispatch(nbt, "object", &OBJECTS, regs)
}

fn profile(nbt: &Nbt, regs: &Registries) -> bool {
    table::load("minecraft:profile", nbt, regs).is_some()
}
