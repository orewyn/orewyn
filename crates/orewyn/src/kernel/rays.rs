//! The boxes that `host:rays/query` hits: published at the end of a tick, once a plugin
//! imports the call.

use std::collections::BTreeMap;

use orewyn_shared::world::physics::Aabb;

use crate::kernel::entities::target_size;
use crate::kernel::tick::State;
use crate::kernel::worlds::Target;
use crate::model::GameMode;

impl State {
    /// Publishes what plugins read of entities in the next tick.
    pub(crate) fn publish_reads(&mut self) {
        self.publish_entities();
        self.publish_named_entities();
        self.publish_targets();
        self.publish_placed();
    }

    /// Publishes where the entities and the players are.
    fn publish_targets(&mut self) {
        if !self.worlds.wants_targets() {
            return;
        }
        let mut worlds: BTreeMap<String, Vec<Target>> = BTreeMap::new();
        for entity in self.entities.all.values() {
            let Some(kind) = entity.kind.info().map(|k| k.name) else {
                continue;
            };
            let Some((width, height)) = target_size(kind, entity) else {
                continue;
            };
            worlds
                .entry(entity.world.clone())
                .or_default()
                .push(Target {
                    uuid: entity.uuid.as_u128(),
                    kind,
                    owner: entity.owner.clone(),
                    player: None,
                    body: Aabb::of_entity(entity.position, width, height),
                });
        }
        for (&uuid, &id) in &self.players {
            let Some(world) = self.members.get(&id) else {
                continue;
            };
            if self.mode_of(id) == GameMode::Spectator || self.deaths.is_dead(id) {
                continue;
            }
            let Some((_, body, _)) = self.box_of(id) else {
                continue;
            };
            worlds.entry(world.clone()).or_default().push(Target {
                uuid: uuid.as_u128(),
                kind: "player",
                owner: None,
                player: Some(self.handles.ensure(id)),
                body,
            });
        }
        self.worlds.publish_targets(worlds);
    }
}
