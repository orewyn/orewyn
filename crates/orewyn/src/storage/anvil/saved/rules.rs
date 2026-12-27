//! `game_rules.dat`: each rule's ID and value.

use std::io;
use std::path::PathBuf;

use crate::model::rules::SavedRules;
use crate::model::{Difficulty, GameMode};
use crate::vanilla::rules::game_rules::{GameRule, GameRules, RuleKind, RuleValue};
use crate::wire::Nbt;

use super::{Fields, byte, invalid, read_data, write_data};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::WorldFolder;

const FILE: &str = "game_rules.dat";

impl WorldFolder {
    /// The game rules of the save, or `None` if it has no file. A rule that the
    /// file leaves out has its default.
    ///
    /// # Errors
    ///
    /// Fails if the file is not valid or a value does not fit its rule.
    pub fn read_game_rules(&self) -> Result<Option<GameRules>, AnvilError> {
        let path = self.saved_path(FILE);
        let Some(data) = read_data(&path)? else {
            return Ok(None);
        };
        let fields = Fields {
            path: &path,
            data: &data,
        };
        let mut rules = GameRules::default();
        for rule in GameRule::ALL {
            if data.get(rule.id()).is_none() {
                continue;
            }
            let value = match rule.kind() {
                RuleKind::Bool { .. } => RuleValue::Bool(fields.bool(rule.id())?),
                RuleKind::Int { .. } => RuleValue::Int(fields.int(rule.id())?),
            };
            // A load is not a change that anyone has to hear of.
            let _ = rules
                .set(rule, value)
                .map_err(|_| invalid(&path, rule.id()))?;
        }
        Ok(Some(rules))
    }

    /// Writes the game rules of the save. An experiment's rule is written only
    /// if the file has it or it was changed, as vanilla leaves it out.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written.
    pub fn write_game_rules(&self, rules: &GameRules, data_version: i32) -> Result<(), AnvilError> {
        let path = self.saved_path(FILE);
        let old = read_data(&path)?.unwrap_or_default();
        let values = GameRule::ALL
            .into_iter()
            .filter(|&r| {
                !r.is_experimental()
                    || old.get(r.id()).is_some()
                    || rules.value(r) != r.default_value()
            })
            .map(|r| {
                let value = match rules.value(r) {
                    RuleValue::Bool(b) => byte(b),
                    RuleValue::Int(i) => Nbt::Int(i),
                };
                (r.id(), value)
            })
            .collect();
        write_data(&path, data_version, values)
    }
}

/// The game rules of one save folder, as a running instance keeps them.
#[derive(Debug, Clone)]
pub struct AnvilRules {
    /// The save.
    pub folder: PathBuf,
    /// The save is never written.
    pub read_only: bool,
}

impl SavedRules for AnvilRules {
    fn read(&self) -> io::Result<Option<GameRules>> {
        let folder = WorldFolder::new(&self.folder);
        folder.read_game_rules().map_err(io::Error::other)
    }

    fn write(&self, rules: &GameRules) -> io::Result<()> {
        if self.read_only {
            return Ok(());
        }
        let version = i32::try_from(crate::vanilla::progress::DATA_VERSION).unwrap_or(i32::MAX);
        WorldFolder::new(&self.folder)
            .write_game_rules(rules, version)
            .map_err(io::Error::other)
    }

    fn difficulty(&self) -> io::Result<Option<Difficulty>> {
        let folder = WorldFolder::new(&self.folder);
        folder.read_difficulty().map_err(io::Error::other)
    }

    fn set_difficulty(&self, difficulty: Difficulty) -> io::Result<()> {
        if self.read_only {
            return Ok(());
        }
        WorldFolder::new(&self.folder)
            .write_difficulty(difficulty)
            .map_err(io::Error::other)
    }

    fn default_game_mode(&self) -> io::Result<Option<GameMode>> {
        let folder = WorldFolder::new(&self.folder);
        folder.read_default_game_mode().map_err(io::Error::other)
    }

    fn set_default_game_mode(&self, mode: GameMode) -> io::Result<()> {
        if self.read_only {
            return Ok(());
        }
        WorldFolder::new(&self.folder)
            .write_default_game_mode(mode)
            .map_err(io::Error::other)
    }
}
