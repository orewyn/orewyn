//! `players/data/<uuid>.dat`: the data of one player in the vanilla format
//! ([ADR-0152](../../../docs/adr/ADR-0152-player-data-in-the-vanilla-format.md)).
//!
//! orewyn writes only the keys it owns and leaves every other key of an
//! existing file unchanged.

use crate::model::full_health;
use crate::model::item::{ItemTable, RecipeBook};
use crate::model::{
    BlockPlace, EffectInstance, Experience, RespawnPoint, SavedExposure, SavedFood, SavedItems,
    WaypointIcon,
};
use crate::storage::file::{MAX_DAT, read_within};
use crate::wire::{Nbt, NbtCompound, NbtList};
use uuid::Uuid;

use crate::storage::anvil::book::{read_book, write_book};
use crate::storage::anvil::effects::{read_effects, write_effects};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::experience::{read_experience, write_experience};
use crate::storage::anvil::exposure::{read_exposure, write_exposure};
use crate::storage::anvil::food::{read_food, write_food};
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
    /// The player's tags, as vanilla's `Tags`.
    pub tags: Vec<String>,
    /// Where the player respawns, if not at the world's spawn point.
    pub respawn: Option<RespawnPoint>,
    /// Where the player last died.
    pub last_death: Option<BlockPlace>,
    /// The active status effects.
    pub effects: Vec<EffectInstance>,
    /// The yellow hearts.
    pub absorption: f32,
    /// The hunger of the player.
    pub food: SavedFood,
    /// The fire, air and cold of the player.
    pub exposure: SavedExposure,
}

#[cfg(feature = "instance")]
mod bytes;
mod inventory;
mod last_death;
mod plugin_data;
mod respawn;
mod tags;

#[cfg(feature = "instance")]
pub(crate) use bytes::{
    ProgressFile, decode_player, encode_player, player_nbt, player_of_nbt, player_values, progress_text, with_player_values,
    with_progress_text,
};
use inventory::{read_items, write_items};
use tags::{read_tags, write_tags};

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
        Some(Nbt::Float(v)) if v.is_finite() && *v >= 0.0 => *v,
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
        tags: read_tags(root),
        last_death: last_death::read(root),
        effects,
        absorption,
        food: read_food(root),
        exposure: read_exposure(root),
    })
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
        write(&mut root, data, data_version);
        write_gzip_nbt(&path, &root)
    }

    /// Replaces a player's file.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    pub(crate) fn write_player_bytes(&self, uuid: Uuid, bytes: &[u8]) -> Result<(), AnvilError> {
        let path = self.player_dat(uuid);
        orewyn_storage::file::write_atomic(&path, bytes).map_err(|e| AnvilError::io(&path, e))
    }

    /// The bytes of a player's file, or `None` if the world has none.
    ///
    /// # Errors
    ///
    /// The file exists but cannot be read.
    pub fn read_player_bytes(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, AnvilError> {
        let path = self.player_dat(uuid);
        match read_within(&path, MAX_DAT) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AnvilError::io(&path, e)),
        }
    }
}

/// Puts what orewyn owns into `root` and leaves every other key.
fn write(root: &mut NbtCompound, data: &PlayerData, data_version: i32) {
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
    write_items(root, &data.items);
    write_experience(root, data.experience);
    write_book(root, &data.recipes);
    write_icon(root, &data.waypoint);
    respawn::write(root, data.respawn.as_ref());
    last_death::write(root, data.last_death.as_ref());
    write_effects(root, &data.effects, data.absorption);
    write_food(root, data.food);
    write_exposure(root, data.exposure);
    write_tags(root, &data.tags);
}

#[cfg(test)]
mod tests;
