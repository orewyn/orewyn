//! How high the eyes of each player and entity are, while a plugin imports the call.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::physics::Build;
use uuid::Uuid;

use crate::kernel::entities::eye_height;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The eyes of a player who lies in a bed, as vanilla's sleeping pose.
const SLEEPING: f32 = 0.2;

/// What was published, to find what to take away again.
#[derive(Debug, Default)]
pub(super) struct Eyes {
    /// Whether the entities have been published once.
    primed: bool,
    entities: BTreeMap<EntityId, Uuid>,
    players: BTreeMap<EntityId, Uuid>,
}

impl State {
    pub(super) fn publish_eyes(&mut self, changed: &[EntityId]) {
        if !self.worlds.wants_eye_heights() {
            return;
        }
        let worlds = Arc::clone(&self.worlds);
        let mut eyes = std::mem::take(&mut self.reads.eyes);
        let all = (!eyes.primed).then(|| self.all_entities());
        let changed = all.as_deref().unwrap_or(changed);
        eyes.primed = true;
        worlds.update_eye_heights(|held| {
            // All that was published goes first: a new one may have the UUID of an old one.
            for id in changed {
                if let Some(uuid) = eyes.entities.remove(id) {
                    held.remove(&uuid);
                }
            }
            eyes.players.retain(|id, uuid| {
                let stays = self.players.get(uuid) == Some(id);
                if !stays {
                    held.remove(uuid);
                }
                stays
            });
            for &id in changed {
                let Some(entity) = self.entities.all.get(&id) else {
                    continue;
                };
                if let Some(height) = eye_height(entity) {
                    eyes.entities.insert(id, entity.uuid);
                    held.insert(entity.uuid, height);
                }
            }
            // A change of pose marks nothing, so each player is looked at.
            for (&uuid, &id) in &self.players {
                let height = self.player_eye_height(id);
                eyes.players.insert(id, uuid);
                if held.get(&uuid) != Some(&height) {
                    held.insert(uuid, height);
                }
            }
        });
        self.reads.eyes = eyes;
    }

    /// The eyes of a player in the pose that they are in.
    fn player_eye_height(&self, player: EntityId) -> f32 {
        let body = self.bodies.get(&player);
        let stance = body.map(|b| b.stance).unwrap_or_default();
        let [standing, crouching, flat] = Build::PLAYER.eyes;
        if stance.sleeping.is_some() {
            SLEEPING
        } else if stance.gliding || stance.swimming {
            flat
        } else if stance.sneaking && !self.is_flying(player) {
            // Sneak takes a flying player down, and does not make them crouch.
            crouching
        } else {
            standing
        }
    }
}
