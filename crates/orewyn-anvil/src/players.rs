//! `players/data/<uuid>.dat`: the data of one player in the vanilla format
//! ([ADR-0152](../../../docs/adr/ADR-0152-player-data-in-the-vanilla-format.md)).
//!
//! Orewyn writes only the keys it owns and leaves every other key of an
//! existing file unchanged.

use crate::model::full_health;
use crate::model::item::{ItemTable, RecipeBook};
use crate::model::{
    BlockPlace, EffectInstance, Experience, RespawnPoint, RootVehicle, SavedAttribute,
    SavedExposure, SavedFood, SavedItems, Shoulders, WaypointIcon,
};
use crate::wire::{Nbt, NbtCompound};
use uuid::Uuid;

use crate::book::{read_book, write_book};
use crate::effects::{read_effects, write_effects};
use crate::error::AnvilError;
use crate::experience::{read_experience, write_experience};
use crate::exposure::{read_exposure, write_exposure};
use crate::food::{read_food, write_food};
use crate::level::write_gzip_nbt;
use crate::locator_icon::{read_icon, write_icon};
use crate::tag::list;
use crate::world::{WorldFolder, read_gzip_nbt};

/// What Orewyn keeps of a player.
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
    /// The post effects on the screen, as vanilla's `post_effects`.
    pub post_effects: Vec<String>,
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
    /// What sits on the shoulders.
    pub shoulders: Shoulders,
    /// The attributes that were changed.
    pub attributes: Vec<SavedAttribute>,
    /// The vehicle that left with the player.
    pub root_vehicle: Option<RootVehicle>,
}

mod attributes;
mod bytes;
mod from_saved;
mod inventory;
pub(crate) mod last_death;
mod plugin_data;
mod post_effects;
pub(crate) mod respawn;
mod root_vehicle;
mod shoulders;
mod tags;

pub use bytes::{
    ProgressFile, decode_player, encode_player, player_file_nbt, player_nbt, player_of_nbt,
    player_values, progress_text, with_player_values, with_progress_text,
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
        post_effects: post_effects::read(root),
        last_death: last_death::read(root),
        effects,
        absorption,
        food: read_food(root),
        exposure: read_exposure(root),
        shoulders: shoulders::read(root),
        attributes: attributes::read(root),
        root_vehicle: root_vehicle::read(root),
    })
}

impl WorldFolder {
    fn player_dat(&self, uuid: Uuid) -> std::path::PathBuf {
        self.root().join(format!("players/data/{uuid}.dat"))
    }

    /// The saved data of a player, or `None` if the world has none, or a
    /// file without the keys that Orewyn reads.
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
        let mut root = read_gzip_nbt(&path)?;
        self.worlds.to_worlds(&mut root);
        Ok(read(&root, items))
    }

    /// Writes the data of a player into its file. A file that already holds it is not
    /// written.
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
        let before = path.exists().then(|| read_gzip_nbt(&path)).transpose()?;
        let mut root = before.clone().unwrap_or_default();
        write(&mut root, data, data_version);
        self.worlds.to_dimensions(&mut root);
        if before.as_ref() == Some(&root) {
            return Ok(());
        }
        write_gzip_nbt(&path, &root)
    }
}

impl PlayerData {
    /// The keys of a player's compound, without what only a file has.
    pub(crate) fn to_nbt(&self) -> NbtCompound {
        let mut root = NbtCompound::new();
        write(&mut root, self, 0);
        root.remove("DataVersion");
        root
    }
}

/// Puts what Orewyn owns into `root` and leaves every other key.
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
    shoulders::write(root, &data.shoulders);
    write_tags(root, &data.tags);
    post_effects::write(root, &data.post_effects);
    attributes::write(root, &data.attributes);
    root_vehicle::write(root, data.root_vehicle.as_ref());
}

#[cfg(test)]
mod tests;
