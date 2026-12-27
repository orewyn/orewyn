//! The components that vanilla has no packet codec of its own for: the client gets the value
//! as the save codec writes it. What a creative client sends back is checked for the shape that
//! codec reads, because a value of another shape would disconnect whoever is shown the item.

use crate::protocol::{Identifier, Nbt};

use crate::edge::components::form::{Form, Stored};
use crate::edge::components::refs::Set;
use crate::edge::components::registries::Registries;
use crate::edge::components::table;
use crate::edge::components::values::entries;

/// A value that is stored as it is sent, if it passes the check.
pub(crate) struct Saved(pub fn(&Nbt, &Registries) -> bool);

impl Form<Nbt> for Saved {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<Nbt> {
        (self.0)(nbt, regs).then(|| nbt.clone())
    }

    fn save(&self, value: &Nbt, regs: &Registries) -> Option<Nbt> {
        self.load(value, regs)
    }
}

/// A compound whose every entry passes.
fn each(nbt: &Nbt, passes: impl Fn(&str, &Nbt) -> bool) -> bool {
    nbt.as_compound()
        .is_some_and(|c| c.iter().all(|(key, value)| passes(key, value)))
}

fn number(nbt: Option<&Nbt>) -> bool {
    matches!(
        nbt,
        Some(
            Nbt::Byte(_)
                | Nbt::Short(_)
                | Nbt::Int(_)
                | Nbt::Long(_)
                | Nbt::Float(_)
                | Nbt::Double(_)
        )
    )
}

fn identifier(nbt: &Nbt) -> bool {
    nbt.as_str().is_some_and(|s| Identifier::new(s).is_ok())
}

/// `intangible_projectile`: a compound, whatever it holds.
pub(crate) fn unit(nbt: &Nbt, _: &Registries) -> bool {
    nbt.as_compound().is_some()
}

/// The recipes of a knowledge book.
pub(crate) fn recipes(nbt: &Nbt, _: &Registries) -> bool {
    entries(nbt).is_some_and(|list| list.iter().all(identifier))
}

/// The loot table that fills a container when it is first opened.
pub(crate) fn container_loot(nbt: &Nbt, _: &Registries) -> bool {
    nbt.as_compound().is_some_and(|c| {
        c.get("loot_table").is_some_and(identifier)
            && c.get("seed").is_none_or(|seed| number(Some(seed)))
    })
}

/// The property that a debug stick changes, for each block.
pub(crate) fn debug_stick_state(nbt: &Nbt, regs: &Registries) -> bool {
    each(nbt, |block, property| {
        regs.id("block", block).is_some() && property.as_str().is_some()
    })
}

/// The marks on a map, by their names.
pub(crate) fn map_decorations(nbt: &Nbt, regs: &Registries) -> bool {
    each(nbt, |_, mark| {
        mark.as_compound().is_some_and(|c| {
            let kind = c.get("type").and_then(Nbt::as_str);
            kind.is_some_and(|kind| regs.id("map_decoration_type", kind).is_some())
                && ["x", "z", "rotation"].iter().all(|key| number(c.get(key)))
        })
    })
}

/// One behaviour by name, or a list of behaviours.
pub(crate) fn dispense_behavior(nbt: &Nbt, regs: &Registries) -> bool {
    match nbt {
        Nbt::String(name) => regs.id("dispense_behavior", name).is_some(),
        _ => entries(nbt).is_some_and(|list| {
            list.iter().all(|behaviour| {
                behaviour
                    .as_compound()
                    .and_then(|c| c.get("type").and_then(Nbt::as_str))
                    .is_some_and(|kind| regs.id("dispense_behavior_type", kind).is_some())
            })
        }),
    }
}

/// A whole number, or `{min, max}` with the bounds in order.
fn bounds(nbt: &Nbt, regs: &Registries) -> bool {
    let Some(range) = nbt.as_compound() else {
        return i32::load(nbt, regs).is_some();
    };
    let end = |key| range.get(key).map(|end| i32::load(end, regs));
    match (end("min"), end("max")) {
        (Some(None), _) | (_, Some(None)) => false,
        (Some(min), Some(max)) => min <= max,
        _ => true,
    }
}

/// The item that opens a locked container: vanilla's item predicate.
pub(crate) fn lock(nbt: &Nbt, regs: &Registries) -> bool {
    let Some(predicate) = nbt.as_compound() else {
        return false;
    };
    let part = |key, passes: &dyn Fn(&Nbt) -> bool| predicate.get(key).is_none_or(passes);
    part("items", &|items| Set("item").load(items, regs).is_some())
        && part("count", &|count| bounds(count, regs))
        && part("components", &|exact| {
            each(exact, |name, value| {
                // Only what is saved: the rest has no codec that vanilla could read it with.
                table::load(name, value, regs)
                    .is_some_and(|component| table::save(&component, regs).is_some())
            })
        })
        && part("predicates", &|partial| {
            // A component's name alone asks only that it is there, with an empty compound.
            each(partial, |name, value| {
                regs.id("data_component_predicate_type", name).is_some()
                    || (regs.id("data_component_type", name).is_some()
                        && value.as_compound().is_some())
            })
        })
}
