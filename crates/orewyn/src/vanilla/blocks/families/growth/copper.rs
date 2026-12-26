//! Copper ages (`ChangeOverTimeBlock`): faster among older copper, not at all next to younger.

use orewyn_shared::world::ticks::Reaction;

use super::{Cx, Dice, Growth, off, set};
use crate::vanilla::worldgen::features::State;

/// The copper blocks that vanilla's `WeatheringCopper` lists, without their age.
const FAMILIES: &[&str] = &[
    "copper_block",
    "cut_copper",
    "chiseled_copper",
    "cut_copper_slab",
    "cut_copper_stairs",
    "copper_door",
    "copper_trapdoor",
    "copper_bars",
    "copper_grate",
    "copper_bulb",
    "copper_lantern",
    "copper_chest",
    "copper_golem_statue",
    "lightning_rod",
    "copper_chain",
];

/// The age of a copper block that is not waxed, 0 to 3, and its family.
fn age_of(name: &str) -> Option<(u8, &'static str)> {
    let name = name.strip_prefix("minecraft:")?;
    let (age, rest) = [(1, "exposed_"), (2, "weathered_"), (3, "oxidized_")]
        .iter()
        .find_map(|(age, prefix)| Some((*age, name.strip_prefix(prefix)?)))
        .unwrap_or((0, name));
    // Aged full blocks are `exposed_copper`, not `exposed_copper_block`.
    let rest = if age > 0 && rest == "copper" {
        "copper_block"
    } else {
        rest
    };
    let family = FAMILIES.iter().find(|f| **f == rest)?;
    Some((age, family))
}

/// Whether the block still ages.
pub(crate) fn ages(name: &str) -> bool {
    age_of(name).is_some_and(|(age, _)| age < 3)
}

/// The block of a family at an age.
fn block_of(age: u8, family: &str) -> String {
    let prefix = ["", "exposed_", "weathered_", "oxidized_"];
    let prefix = prefix.get(usize::from(age)).copied().unwrap_or("");
    let family = if age > 0 && family == "copper_block" {
        "copper"
    } else {
        family
    };
    format!("minecraft:{prefix}{family}")
}

/// The same state of another block.
fn same_state(cx: Cx<'_>, block: &str) -> State {
    let out = cx.w.like(cx.state, block);
    out.unwrap_or_else(|| cx.default_of(block))
}

/// The block that an axe turns unwaxed copper of the name into: one stage less weathered.
pub(crate) fn scraped(name: &str) -> Option<String> {
    let (age, family) = age_of(name)?;
    Some(block_of(age.checked_sub(1)?, family))
}

/// Whether vanilla's `WeatheringCopper` lists the block.
pub(crate) fn is_copper(name: &str) -> bool {
    age_of(name).is_some()
}

/// The block of the family of weathered copper that has not weathered.
pub(crate) fn unaged(name: &str) -> Option<String> {
    let (age, family) = age_of(name)?;
    (age > 0).then(|| block_of(0, family))
}

/// Counts the copper around: none when some is younger, else how many are as old and older.
fn around(cx: Cx<'_>, age: u8) -> Option<(u16, u16)> {
    let (mut same, mut older) = (0, 0);
    for dx in -4_i32..=4 {
        let left = 4 - dx.abs();
        for dy in -left..=left {
            let rest = left - dy.abs();
            for dz in -rest..=rest {
                if (dx, dy, dz) == (0, 0, 0) {
                    continue;
                }
                let other = cx.w.name(cx.at(off(cx.pos, dx, dy, dz)));
                match age_of(other) {
                    Some((found, _)) if found < age => return None,
                    Some((found, _)) if found > age => older += 1,
                    Some(_) => same += 1,
                    None => {}
                }
            }
        }
    }
    Some((same, older))
}

pub(crate) struct Copper;

impl Growth for Copper {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        let Some((age, family)) = age_of(cx.w.name(cx.state)) else {
            return Reaction::default();
        };
        // The lower half of a door ages for both.
        if cx.w.prop(cx.state, "half") == "upper" && family == "copper_door" {
            return Reaction::default();
        }
        if !dice.chance(0.056_888_89) {
            return Reaction::default();
        }
        let Some((same, older)) = around(cx, age) else {
            return Reaction::default();
        };
        let share = f32::from(older + 1) / f32::from(older + same + 1);
        let speed = if age == 0 { 0.75 } else { 1.0 };
        if !dice.chance(share * share * speed) {
            return Reaction::default();
        }
        let block = block_of(age + 1, family);
        let mut blocks = vec![(cx.pos, same_state(cx, &block))];
        if family == "copper_door" {
            let above = off(cx.pos, 0, 1, 0);
            let upper = Cx {
                state: cx.at(above),
                ..cx
            };
            blocks.push((above, same_state(upper, &block)));
        }
        set(blocks)
    }
}
