//! The difficulty of each world: the config's, else the save's, else vanilla's `easy`. Worlds
//! of one save share it.

use std::collections::BTreeMap;

use crate::model::{Difficulty, PlayerCommand};

use crate::kernel::split::{Part, Split};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The difficulties that were read or set, by world.
#[derive(Debug, Default)]
pub(crate) struct Difficulties(BTreeMap<String, Difficulty>);

/// Kept by world, so the rows move with their worlds.
impl Split for Difficulties {
    fn split(&mut self, part: &Part) -> Self {
        let Self(worlds) = self;
        Self(worlds.split(part))
    }

    fn join(&mut self, other: Self) {
        let Self(worlds) = other;
        self.0.join(worlds);
    }
}

impl Difficulties {
    pub(crate) fn forget(&mut self, world: &str) {
        self.0.remove(world);
    }
}

impl State {
    /// The difficulty of a world.
    pub(crate) fn difficulty_of(&mut self, world: &str) -> Difficulty {
        if self.is_hardcore(world) {
            return Difficulty::Hard;
        }
        if let Some(&difficulty) = self.rules.1.0.get(world) {
            return difficulty;
        }
        let set = self.player_settings.difficulties.get(world).copied();
        let difficulty = set.or_else(|| {
            let slot = self.commands.rules.get(world)?;
            slot.saved.difficulty().unwrap_or_else(|e| {
                tracing::warn!(
                    minecraft.world.id = %world,
                    exception.message = %e,
                    "the difficulty was not read"
                );
                None
            })
        });
        let difficulty = difficulty.unwrap_or_default();
        self.rules.1.0.insert(world.to_owned(), difficulty);
        difficulty
    }

    /// Whether the world is hardcore.
    pub(crate) fn is_hardcore(&self, world: &str) -> bool {
        self.player_settings.hardcore.contains(world)
    }

    /// Sets the difficulty of a world and of those that share its save, saves it and tells
    /// their players.
    pub(crate) fn set_difficulty(&mut self, world: &str, difficulty: Difficulty) {
        // As vanilla: a hardcore world answers the command and stays hard.
        let difficulty = if self.is_hardcore(world) {
            Difficulty::Hard
        } else {
            difficulty
        };
        let changed = self.difficulty_of(world) != difficulty;
        let slot = self.commands.rules.get(world);
        if let Some(Err(e)) = slot.map(|s| s.saved.set_difficulty(difficulty)) {
            tracing::warn!(
                minecraft.world.id = %world,
                exception.message = %e,
                "the difficulty was not saved"
            );
        }
        let id = slot.map(|s| s.id.clone());
        let shared = self.commands.rules.iter();
        let mut worlds: Vec<String> = shared
            .filter(|(_, s)| Some(&s.id) == id.as_ref())
            .map(|(w, _)| w.clone())
            .collect();
        if worlds.is_empty() {
            worlds.push(world.to_owned());
        }
        for other in &worlds {
            self.rules.1.0.insert(other.clone(), difficulty);
        }
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            if self
                .members
                .get(&player)
                .is_some_and(|w| worlds.contains(w))
            {
                self.send_command(player, PlayerCommand::Difficulty(difficulty));
            }
        }
        if changed {
            self.settings_changed(world, "difficulty");
        }
    }

    /// Tells a client the difficulty of the world that it is in.
    pub(crate) fn show_difficulty(&mut self, player: EntityId) {
        if let Some(world) = self.members.get(&player).cloned() {
            let difficulty = self.difficulty_of(&world);
            self.send_command(player, PlayerCommand::Difficulty(difficulty));
        }
    }
}
