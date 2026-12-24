//! Explorer maps become their own items, and `map_color` goes.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{
    compound_at, ensure_namespaced, str_at, text_tag,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(5008, "explorer map items")
};

/// The target decoration, the new item, and the name the old loot tables gave.
const MAPS: &[(&str, &str, &str)] = &[
    ("mansion", "woodland_explorer_map", "mansion"),
    ("monument", "ocean_explorer_map", "monument"),
    ("trial_chambers", "trial_explorer_map", "trial_chambers"),
    ("jungle_temple", "jungle_explorer_map", "explorer_jungle"),
    ("swamp_hut", "swamp_explorer_map", "explorer_swamp"),
    ("village_desert", "desert_village_map", "village_desert"),
    ("village_plains", "plains_village_map", "village_plains"),
    ("village_savanna", "savanna_village_map", "village_savanna"),
    ("village_snowy", "snowy_village_map", "village_snowy"),
    ("village_taiga", "taiga_village_map", "village_taiga"),
    ("red_x", "buried_treasure_map", "buried_treasure"),
];

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    let target = if str_at(c, "id") == Some("minecraft:filled_map") {
        compound_at(c, "components")
            .and_then(|m| compound_at(m, "minecraft:map_decorations"))
            .and_then(|d| compound_at(d, "+"))
            .and_then(|d| str_at(d, "type"))
            .map(ensure_namespaced)
    } else {
        None
    };
    let map = MAPS
        .iter()
        .find(|(kind, ..)| target.as_deref() == Some(&format!("minecraft:{kind}")));
    if let Some((_, id, name)) = map {
        c.insert("id", text_tag(format!("minecraft:{id}")));
        let name = format!("filled_map.{name}");
        child(c, "components", |m| {
            if translate_of(m) == Some(name.as_str()) {
                m.remove("minecraft:item_name");
            }
            Ok(())
        })?;
    }
    child(c, "components", |m| {
        m.remove("minecraft:map_color");
        Ok(())
    })
}

/// The translation key of the item name.
pub(crate) fn translate_of(components: &NbtCompound) -> Option<&str> {
    compound_at(components, "minecraft:item_name").and_then(|n| str_at(n, "translate"))
}
