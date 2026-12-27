//! `data/orewyn/default_game_mode.dat` of a save: the game mode of new players that a command
//! or a plugin set. The `GameType` of `level.dat` is not read, as every vanilla save has one
//! and it would hide the config's `gamemode`
//! ([ADR-0682](../../../../../../docs/adr/ADR-0682-a-set-default-game-mode-is-kept.md)).

use std::path::PathBuf;

use crate::model::GameMode;
use crate::wire::Nbt;

use super::{invalid, read_data, write_data};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;

const FILE: &str = "data/orewyn/default_game_mode.dat";
const KEY: &str = "mode";

impl WorldFolder {
    fn default_game_mode_path(&self) -> PathBuf {
        self.root().join(FILE)
    }

    /// The default game mode that was set, or `None` if the save has no file.
    ///
    /// # Errors
    ///
    /// Fails if the file is not valid or names no game mode.
    pub fn read_default_game_mode(&self) -> Result<Option<GameMode>, AnvilError> {
        let path = self.default_game_mode_path();
        let Some(data) = read_data(&path)? else {
            return Ok(None);
        };
        let mode = data.get(KEY).and_then(|n| match n {
            Nbt::String(name) => GameMode::parse(name),
            _ => None,
        });
        mode.map(Some).ok_or_else(|| invalid(&path, KEY))
    }

    /// Writes the default game mode of the save.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written.
    pub fn write_default_game_mode(&self, mode: GameMode) -> Result<(), AnvilError> {
        let path = self.default_game_mode_path();
        let version = i32::try_from(crate::vanilla::progress::DATA_VERSION).unwrap_or(i32::MAX);
        let value = Nbt::String(mode.name().into());
        write_data(&path, version, vec![(KEY, value)])
    }
}
