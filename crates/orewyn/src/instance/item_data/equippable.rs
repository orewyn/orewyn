//! What the `equippable` component of an item says about wearing it.

use serde_json::Value;

use crate::model::EquipmentSlot;
use crate::model::item::Equip;

pub(super) fn equip(components: &Value) -> Option<Equip> {
    let slot = components.get("minecraft:equippable")?.get("slot")?;
    Some(match slot.as_str()? {
        "head" => Equip::Head,
        "chest" => Equip::Chest,
        "legs" => Equip::Legs,
        "feet" => Equip::Feet,
        "offhand" => Equip::OffHand,
        _ => return None,
    })
}

pub(super) fn equip_sound(components: &Value) -> Option<String> {
    let sound = components.get("minecraft:equippable")?.get("equip_sound");
    // The reports leave out the default.
    let sound = sound.map_or(Some("item.armor.equip_generic"), Value::as_str)?;
    Some(sound.strip_prefix("minecraft:").unwrap_or(sound).to_owned())
}

pub(super) fn swappable(components: &Value) -> bool {
    components.get("minecraft:equippable").is_some_and(|e| {
        // The reports leave out the default.
        e.get("swappable").and_then(Value::as_bool).unwrap_or(true)
    })
}

pub(super) fn sheared(components: &Value) -> Option<(EquipmentSlot, String)> {
    let equippable = components.get("minecraft:equippable")?;
    if equippable.get("can_be_sheared").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let slot = match equippable.get("slot")?.as_str()? {
        "mainhand" => EquipmentSlot::MainHand,
        "offhand" => EquipmentSlot::OffHand,
        "feet" => EquipmentSlot::Feet,
        "legs" => EquipmentSlot::Legs,
        "chest" => EquipmentSlot::Chest,
        "head" => EquipmentSlot::Head,
        "body" => EquipmentSlot::Body,
        "saddle" => EquipmentSlot::Saddle,
        _ => return None,
    };
    // The reports leave out the default.
    let sound = equippable.get("shearing_sound");
    let sound = sound.map_or(Some("item.shears.snip"), Value::as_str)?;
    let sound = sound.strip_prefix("minecraft:").unwrap_or(sound);
    Some((slot, sound.to_owned()))
}
