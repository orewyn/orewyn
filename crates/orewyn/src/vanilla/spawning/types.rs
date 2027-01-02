//! The mob types of `reports/spawn.json`.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::Category;
use super::data::{strip, wrong};
use super::error::SpawnDataError;
use super::kinds::Traits;

/// One mob type.
#[derive(Debug)]
pub(super) struct Kind {
    pub name: String,
    pub category: Category,
    /// Whether vanilla's cycle knows it: its category is not `misc`, which only the rules
    /// of plugins spawn.
    pub natural: bool,
    pub width: f64,
    pub height: f64,
    /// Whether it spawns farther from players than it despawns.
    pub far: bool,
    /// Its bit in the sets of a block kind.
    pub bit: u128,
    pub traits: Traits,
    pub fire_immune: bool,
    /// The block tag, without `minecraft:`, that keeps blocks from endangering it.
    pub immune: String,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub(super) struct RawType {
    name: String,
    category: String,
    width: f64,
    height: f64,
    far: bool,
    fire_immune: bool,
    immune: String,
}

pub(super) fn kinds(path: &Path, raw: Vec<RawType>) -> Result<Vec<Kind>, SpawnDataError> {
    if raw.len() > 128 {
        return Err(wrong(path, "more than 128 mob types"));
    }
    raw.into_iter()
        .zip(0..)
        .map(|(t, i): (RawType, u32)| {
            let natural = t.category != "misc";
            let category = if natural {
                Category::by_name(&t.category)
                    .ok_or_else(|| wrong(path, format!("unknown category `{}`", t.category)))?
            } else {
                Category::Creature
            };
            Ok(Kind {
                traits: Traits::of(strip(&t.name), category),
                name: strip(&t.name).to_owned(),
                category,
                natural,
                width: t.width,
                height: t.height,
                far: t.far,
                bit: 1 << i,
                fire_immune: t.fire_immune,
                immune: strip(&t.immune).to_owned(),
            })
        })
        .collect()
}
