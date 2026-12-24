//! `players/data/<uuid>.dat`: the data of one player in the vanilla format
//! ([ADR 0201](../../../docs/adr/0201-player-data-in-the-vanilla-format.md)).
//!
//! orewyn writes only the keys it owns and leaves every other key of an
//! existing file unchanged.

use crate::model::full_health;
use crate::model::item::{ItemStack, ItemTable, RecipeBook};
use crate::model::{
    EffectInstance, Experience, RespawnPoint, SavedExposure, SavedFood, SavedItems, WaypointIcon,
};
use crate::wire::{Nbt, NbtCompound, NbtList};
use uuid::Uuid;

use crate::storage::anvil::book::{read_book, write_book};
use crate::storage::anvil::effects::{read_effects, write_effects};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::experience::{read_experience, write_experience};
use crate::storage::anvil::exposure::{read_exposure, write_exposure};
use crate::storage::anvil::food::{read_food, write_food};
use crate::storage::anvil::items::{read_slots, read_stack, write_slots, write_stack};
use crate::storage::anvil::level::write_gzip_nbt;
use crate::storage::anvil::locator_icon::{read_icon, write_icon};
use crate::storage::anvil::world::{WorldFolder, read_gzip_nbt};

/// What orewyn keeps of a player.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerData {
    /// The dimension that the player is in.
    pub dimension: String,
    /// `[x, y, z]`.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// The vanilla game type, 0 survival to 3 spectator.
    pub game_type: i32,
    /// Whether the player flies.
    pub flying: bool,
    /// What the player carries.
    pub items: SavedItems,
    /// The hit points of the player; a file without any, or a dead player's, reads as 20.
    pub health: f32,
    /// The experience of the player.
    pub experience: Experience,
    /// The recipe book of the player.
    pub recipes: RecipeBook,
    /// How the player's waypoint is drawn.
    pub waypoint: WaypointIcon,
    /// Where the player respawns, if not at the world's spawn point.
    pub respawn: Option<RespawnPoint>,
    /// The active status effects.
    pub effects: Vec<EffectInstance>,
    /// The yellow hearts.
    pub absorption: f32,
    /// The hunger of the player.
    pub food: SavedFood,
    /// The fire, air and cold of the player.
    pub exposure: SavedExposure,
}

mod respawn;

fn floats<const N: usize>(
    nbt: Option<&Nbt>,
    get: impl Fn(&Nbt) -> Option<f64>,
) -> Option<[f64; N]> {
    let Some(Nbt::List(list)) = nbt else {
        return None;
    };
    let values: Vec<f64> = list.items().iter().filter_map(get).collect();
    let values: [f64; N] = values.try_into().ok()?;
    values.iter().all(|v| v.is_finite()).then_some(values)
}

fn read_health(root: &NbtCompound) -> f32 {
    match root.get("Health") {
        Some(Nbt::Float(v)) if v.is_finite() && *v > 0.0 => *v,
        _ => full_health(),
    }
}

fn read(root: &NbtCompound, table: &ItemTable) -> Option<PlayerData> {
    let position = floats::<3>(root.get("Pos"), |n| match n {
        Nbt::Double(v) => Some(*v),
        _ => None,
    })?;
    let [yaw, pitch] = floats::<2>(root.get("Rotation"), |n| match n {
        Nbt::Float(v) => Some(f64::from(*v)),
        _ => None,
    })?;
    let game_type = match root.get("playerGameType") {
        Some(Nbt::Int(v)) => *v,
        _ => return None,
    };
    let flying = root
        .get("abilities")
        .and_then(Nbt::as_compound)
        .is_some_and(|a| a.get("flying") == Some(&Nbt::Byte(1)));
    #[allow(clippy::cast_possible_truncation, reason = "read from an f32")]
    let rotation = [yaw as f32, pitch as f32];
    let (effects, absorption) = read_effects(root);
    Some(PlayerData {
        dimension: root.get("Dimension")?.as_str()?.to_owned(),
        position,
        rotation,
        game_type,
        flying,
        items: read_items(root, table),
        health: read_health(root),
        experience: read_experience(root),
        recipes: read_book(root),
        waypoint: read_icon(root),
        respawn: respawn::read(root),
        effects,
        absorption,
        food: read_food(root),
        exposure: read_exposure(root),
    })
}

/// The equipment that vanilla keeps beside the inventory, with its slot in the player's window.
const EQUIPMENT: [(&str, u8); 5] = [
    ("head", 5),
    ("chest", 6),
    ("legs", 7),
    ("feet", 8),
    ("offhand", 45),
];

fn read_items(root: &NbtCompound, table: &ItemTable) -> SavedItems {
    // Vanilla numbers the hotbar 0 to 8, which the window has at 36 to 44.
    let mut inventory: Vec<(u8, ItemStack)> = read_slots(table, root.get("Inventory"))
        .into_iter()
        .filter(|(slot, _)| *slot < 36)
        .map(|(slot, s)| (if slot < 9 { slot + 36 } else { slot }, s))
        .collect();
    if let Some(worn) = root.get("equipment").and_then(Nbt::as_compound) {
        inventory.extend(EQUIPMENT.iter().filter_map(|&(key, slot)| {
            let stack = worn.get(key).and_then(Nbt::as_compound)?;
            Some((slot, read_stack(table, stack)?))
        }));
    }
    inventory.sort_by_key(|s| s.0);
    let selected = match root.get("SelectedItemSlot") {
        Some(Nbt::Int(v)) => u8::try_from(*v).unwrap_or(0).min(8),
        _ => 0,
    };
    SavedItems {
        inventory,
        ender: read_slots(table, root.get("EnderItems")),
        selected,
    }
}

fn write_items(root: &mut NbtCompound, items: &SavedItems) {
    let main = items
        .inventory
        .iter()
        .filter_map(|(slot, stack)| match slot {
            36..45 => Some((slot - 36, stack)),
            9..36 => Some((*slot, stack)),
            _ => None,
        });
    root.insert("Inventory", write_slots(main));
    let mut worn = root
        .get("equipment")
        .and_then(Nbt::as_compound)
        .cloned()
        .unwrap_or_default();
    let mut equipment = NbtCompound::new();
    // Keys that orewyn does not own, such as `body`, stay.
    for (key, value) in std::mem::take(&mut worn).iter() {
        if !EQUIPMENT.iter().any(|e| e.0 == key) {
            equipment.insert(key, value.clone());
        }
    }
    for (key, slot) in EQUIPMENT {
        if let Some((_, stack)) = items.inventory.iter().find(|s| s.0 == slot) {
            equipment.insert(key, Nbt::Compound(write_stack(stack)));
        }
    }
    root.insert("equipment", Nbt::Compound(equipment));
    let ender = items.ender.iter().map(|(slot, stack)| (*slot, stack));
    root.insert("EnderItems", write_slots(ender));
    root.insert("SelectedItemSlot", Nbt::Int(items.selected.into()));
}

fn list(items: Vec<Nbt>) -> Nbt {
    // All items are of one type, so the list is never mixed.
    Nbt::List(NbtList::new(items).unwrap_or_default())
}

impl WorldFolder {
    fn player_dat(&self, uuid: Uuid) -> std::path::PathBuf {
        self.root().join(format!("players/data/{uuid}.dat"))
    }

    /// The saved data of a player, or `None` if the world has none, or a
    /// file without the keys that orewyn reads.
    ///
    /// # Errors
    ///
    /// The file exists but cannot be read.
    pub fn read_player(
        &self,
        uuid: Uuid,
        items: &ItemTable,
    ) -> Result<Option<PlayerData>, AnvilError> {
        let path = self.player_dat(uuid);
        if !path.exists() {
            return Ok(None);
        }
        Ok(read(&read_gzip_nbt(&path)?, items))
    }

    /// Writes the data of a player into its file.
    ///
    /// # Errors
    ///
    /// The old file cannot be read, so it is not overwritten, or the new one
    /// cannot be written.
    pub fn write_player(
        &self,
        uuid: Uuid,
        data: &PlayerData,
        data_version: i32,
    ) -> Result<(), AnvilError> {
        let path = self.player_dat(uuid);
        let mut root = if path.exists() {
            read_gzip_nbt(&path)?
        } else {
            NbtCompound::new()
        };
        let mut abilities = root
            .get("abilities")
            .and_then(Nbt::as_compound)
            .cloned()
            .unwrap_or_default();
        abilities.insert("flying", Nbt::Byte(i8::from(data.flying)));
        root.insert("DataVersion", Nbt::Int(data_version));
        root.insert("Dimension", Nbt::String(data.dimension.clone()));
        root.insert("Pos", list(data.position.map(Nbt::Double).to_vec()));
        root.insert("Rotation", list(data.rotation.map(Nbt::Float).to_vec()));
        root.insert("playerGameType", Nbt::Int(data.game_type));
        root.insert("abilities", Nbt::Compound(abilities));
        root.insert("Health", Nbt::Float(data.health));
        write_items(&mut root, &data.items);
        write_experience(&mut root, data.experience);
        write_book(&mut root, &data.recipes);
        write_icon(&mut root, &data.waypoint);
        respawn::write(&mut root, data.respawn.as_ref());
        write_effects(&mut root, &data.effects, data.absorption);
        write_food(&mut root, data.food);
        write_exposure(&mut root, data.exposure);
        write_gzip_nbt(&path, &root)
    }
}

#[cfg(test)]
mod tests;
