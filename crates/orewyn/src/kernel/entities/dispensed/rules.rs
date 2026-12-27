//! Which mob takes what from a dispenser: the `allowed_entities` of the items, and which slots each
//! mob can use and a dispenser can fill, as in vanilla 26.4.1.

use super::Wearer;
use crate::model::EquipmentSlot;
use crate::model::item::Mount;

/// The body or saddle slot of an item, by its name. `None` for what goes elsewhere.
pub(in crate::kernel::entities) fn slot(item: &str) -> Option<EquipmentSlot> {
    let item = item.strip_prefix("minecraft:")?;
    if item == "saddle" {
        return Some(EquipmentSlot::Saddle);
    }
    (!wearers(item).is_empty()).then_some(EquipmentSlot::Body)
}

/// The mobs that wear the item of the body slot, without `minecraft:`.
fn wearers(item: &str) -> &'static [&'static str] {
    match item {
        "wolf_armor" => &["wolf"],
        _ if item.ends_with("_horse_armor") => &["horse", "zombie_horse"],
        _ if item.ends_with("_nautilus_armor") => &["nautilus", "zombie_nautilus"],
        _ if item.ends_with("_harness") => &["happy_ghast"],
        _ if item.ends_with("_carpet") && !item.ends_with("moss_carpet") => {
            &["llama", "trader_llama"]
        }
        _ => &[],
    }
}

const SADDLED: [&str; 11] = [
    "horse",
    "skeleton_horse",
    "zombie_horse",
    "donkey",
    "mule",
    "pig",
    "strider",
    "camel",
    "camel_husk",
    "nautilus",
    "zombie_nautilus",
];

/// Whether `mob` takes `item` into its empty `slot`.
pub(super) fn takes(mob: Wearer, slot: EquipmentSlot, item: &str) -> bool {
    let item = item.strip_prefix("minecraft:").unwrap_or(item);
    let animal = matches!(slot, EquipmentSlot::Body | EquipmentSlot::Saddle);
    let allowed = match slot {
        EquipmentSlot::Saddle => SADDLED.contains(&mob.kind),
        EquipmentSlot::Body => wearers(item).contains(&mob.kind),
        _ => true,
    };
    // Whether the mob has the slot now.
    let usable = match mob.kind {
        "pig" | "strider" | "happy_ghast" if animal => !mob.baby,
        "donkey" | "mule" | "camel" | "camel_husk" if slot == EquipmentSlot::Saddle => {
            !mob.baby && mob.tame
        }
        "nautilus" | "zombie_nautilus" if animal => !mob.baby && mob.tame,
        _ => true,
    };
    // Whether a dispenser may fill it: else only what picks things up takes from one.
    let open = match mob.kind {
        "pig" | "strider" => slot == EquipmentSlot::Saddle,
        "happy_ghast" => slot == EquipmentSlot::Body,
        "nautilus" | "zombie_nautilus" => animal,
        "horse" | "donkey" | "mule" | "llama" | "trader_llama" | "skeleton_horse"
        | "zombie_horse" | "camel" | "camel_husk" => animal && mob.tame,
        _ => false,
    };
    allowed && usable && (open || mob.picks_up)
}

/// Whether the mob counts as tamed: a camel always, a nautilus by its owner, and a horse
/// and its kin by their `Tame`.
pub(super) fn is_tame(kind: &str, mount: Mount, tamed: bool) -> bool {
    match kind {
        "camel" | "camel_husk" => true,
        "nautilus" | "zombie_nautilus" => tamed || mount.owned,
        _ => tamed || mount.tame,
    }
}

/// Whether the mob carries a chest.
pub(super) fn carries(kind: &str) -> bool {
    matches!(kind, "donkey" | "mule" | "llama" | "trader_llama")
}

/// What is heard when the mob is saddled.
pub(in crate::kernel::entities) fn saddle_sound(kind: &str) -> &'static str {
    match kind {
        "pig" => "entity.pig.saddle",
        "strider" => "entity.strider.saddle",
        "camel" => "entity.camel.saddle",
        "camel_husk" => "entity.camel_husk.saddle",
        // ponytail: the same sound under water. Upgrade path: with what the mob is in.
        "nautilus" | "zombie_nautilus" => "item.nautilus_saddle_equip",
        _ => "entity.horse.saddle",
    }
}

/// What is heard when the mob gets its chest.
pub(super) fn chest_sound(kind: &str) -> &'static str {
    match kind {
        "donkey" => "entity.donkey.chest",
        "mule" => "entity.mule.chest",
        _ => "entity.llama.chest",
    }
}

#[cfg(test)]
mod tests;
