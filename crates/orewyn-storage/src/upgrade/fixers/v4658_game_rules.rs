//! 4658: game rules are typed values under `game_rules`, with new names.

use crate::wire::{Nbt, NbtCompound};

use super::game_rule_names::{self, Kind};
use crate::storage::upgrade::block_entities::util::{bool_tag, rename_key};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;
use crate::storage::upgrade::walk;

const FIRE: &str = "minecraft:fire_spread_radius_around_player";

pub(crate) const FIXER: Fixer = Fixer {
    level: Some(|root| walk::data(root, level)),
    ..Fixer::new(4658, "convert the game rules")
};

fn is_true(rules: &NbtCompound, key: &str, default: bool) -> bool {
    rules
        .get(key)
        .and_then(Nbt::as_str)
        .map_or(default, |v| v.eq_ignore_ascii_case("true"))
}

/// The value of a rule in its new type. A number that does not parse stays as it is.
fn convert(old: &Nbt, kind: Kind) -> Nbt {
    let text = old.as_str().unwrap_or("");
    match kind {
        Kind::Bool => bool_tag(text.eq_ignore_ascii_case("true")),
        Kind::NotBool => bool_tag(!text.eq_ignore_ascii_case("true")),
        Kind::Int(min, max) => text
            .parse::<i32>()
            .map_or_else(|_| old.clone(), |v| Nbt::Int(v.clamp(min, max))),
    }
}

/// The two fire rules are one radius; the default radius is not stored.
fn fire(rules: &mut NbtCompound) {
    let radius = if !is_true(rules, "doFireTick", true) {
        Some(0)
    } else if is_true(rules, "allowFireTicksAwayFromPlayer", false) {
        Some(-1)
    } else {
        None
    };
    if let Some(r) = radius {
        rules.insert(FIRE, Nbt::Int(r));
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a walker callback")]
fn convert_all(rules: &mut NbtCompound) -> Result<(), FixError> {
    fire(rules);
    for key in [
        "spawnChunkRadius",
        "entitiesWithPassengersCanUsePortals",
        "gameLoopFunction",
        "doFireTick",
        "allowFireTicksAwayFromPlayer",
    ] {
        rules.remove(key);
    }
    for (old, new, kind) in game_rule_names::RULES {
        if let Some(v) = rules.remove(old) {
            rules.insert(*new, convert(&v, *kind));
        }
    }
    Ok(())
}

fn level(level: &mut NbtCompound) -> Result<(), FixError> {
    rename_key(level, "GameRules", "game_rules");
    child(level, "game_rules", convert_all)
}
