//! The players that the minds of the vanilla mobs notice.

use orewyn_shared::world::Vec3;
use std::collections::BTreeMap;

use orewyn_shared::world::mobs::MobPlayer;

use crate::kernel::combat::Difficulty;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hand};

impl State {
    /// The players of a world whom mobs notice.
    pub(super) fn noticed(&mut self, world: &str) -> Vec<MobPlayer> {
        let peaceful = self.difficulty_of(world) == Difficulty::Peaceful;
        let mut players = Vec::new();
        for (&uuid, &entity) in &self.players {
            let mode = self.worlds.client_of(entity).map(|c| c.mode);
            if self.members.get(&entity).is_none_or(|w| w != world)
                || mode == Some(GameMode::Spectator)
                || self.deaths.is_gone(entity, self.tick)
            {
                continue;
            }
            let Some(at) = self.activity.positions.get(&entity) else {
                continue;
            };
            let held = |hand| self.in_hand(entity, hand).map(|(_, item)| item);
            players.push(MobPlayer {
                id: uuid.as_u128(),
                feet: at.block().into(),
                eye_y: at.y + 1.62,
                held: [held(Hand::Main), held(Hand::Off)],
                frightening: self.frightens(entity),
                harmless: peaceful || mode == Some(GameMode::Creative),
            });
        }
        players.sort_by_key(|p| p.id);
        players
    }

    /// The feet of the owner of each tamed mob whose owner is noticed.
    pub(super) fn owners_in_sight(
        &self,
        ids: &[EntityId],
        players: &[MobPlayer],
    ) -> BTreeMap<EntityId, Vec3> {
        ids.iter()
            .filter_map(|&id| {
                let owner = u128::from_be_bytes(self.entities.all.get(&id)?.tame?.owner);
                let player = players.iter().find(|p| p.id == owner)?;
                Some((id, player.feet))
            })
            .collect()
    }

    /// The feet of the player who hurt each mob, while it remembers them.
    pub(super) fn threats(&self, ids: &[EntityId]) -> BTreeMap<EntityId, Vec3> {
        ids.iter()
            .filter_map(|&id| {
                let by = self.entities.all.get(&id)?.wounds.hurt_by()?;
                Some((id, self.activity.positions.get(&by)?.block().into()))
            })
            .collect()
    }
}
