//! `players/data/<uuid>.dat`: the data of one player in the vanilla format
//! ([ADR 0201](../../../docs/adr/0201-player-data-in-the-vanilla-format.md)).
//!
//! Loam writes only the keys it owns and leaves every other key of an
//! existing file unchanged.

use loam_protocol::{Nbt, NbtCompound, NbtList, Uuid};

use crate::anvil::error::AnvilError;
use crate::anvil::level::write_gzip_nbt;
use crate::anvil::world::{WorldFolder, read_gzip_nbt};

/// What Loam keeps of a player.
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
}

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

fn read(root: &NbtCompound) -> Option<PlayerData> {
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
    Some(PlayerData {
        dimension: root.get("Dimension")?.as_str()?.to_owned(),
        position,
        rotation,
        game_type,
        flying,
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
    /// file without the keys that Loam reads.
    ///
    /// # Errors
    ///
    /// The file exists but cannot be read.
    pub fn read_player(&self, uuid: Uuid) -> Result<Option<PlayerData>, AnvilError> {
        let path = self.player_dat(uuid);
        if !path.exists() {
            return Ok(None);
        }
        Ok(read(&read_gzip_nbt(&path)?))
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
        write_gzip_nbt(&path, &root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_data_round_trips_and_keeps_unknown_keys() {
        let dir = tempfile::tempdir().unwrap();
        let world = WorldFolder::new(dir.path());
        let uuid = Uuid::from_u128(7);
        assert_eq!(world.read_player(uuid).unwrap(), None);
        let data = PlayerData {
            dimension: "minecraft:overworld".into(),
            position: [1.5, 64.0, -2.0],
            rotation: [90.0, 10.0],
            game_type: 1,
            flying: true,
        };
        world.write_player(uuid, &data, 1).unwrap();
        let path = world.player_dat(uuid);
        let mut raw = read_gzip_nbt(&path).unwrap();
        raw.insert("XpLevel", Nbt::Int(30));
        write_gzip_nbt(&path, &raw).unwrap();
        world.write_player(uuid, &data, 1).unwrap();
        assert_eq!(world.read_player(uuid).unwrap(), Some(data));
        let raw = read_gzip_nbt(&path).unwrap();
        assert_eq!(raw.get("XpLevel"), Some(&Nbt::Int(30)));
    }
}
