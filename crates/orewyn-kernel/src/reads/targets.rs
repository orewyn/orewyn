//! The boxes that `host:rays/query` hits, while a plugin imports the call.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::physics::Aabb;
use uuid::Uuid;

use crate::kernel::entities::{Entity, target_size};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::table::Writer;
use crate::kernel::worlds::{Crowd, Target};
use crate::model::GameMode;

/// The world and the west side of a box, under which its crowd keeps it.
type Places = BTreeMap<EntityId, (String, f64)>;
type Crowds = BTreeMap<String, Crowd>;

#[derive(Debug, Default)]
pub(super) struct Targets {
    /// Whether the table has been published once.
    primed: bool,
    entities: Places,
    players: Places,
}

/// Takes the box of `id` out of its crowd.
fn take(places: &mut Places, crowds: &mut Writer<'_, Crowds>, id: EntityId) {
    let Some((world, west)) = places.remove(&id) else {
        return;
    };
    if let Some(crowd) = crowds.get_mut(&world) {
        crowd.remove(id, west);
        if crowd.is_empty() {
            crowds.remove(&world);
        }
    }
}

/// Puts the box of `id` in its place, or takes it away. One that did not change stays.
fn put(
    places: &mut Places,
    crowds: &mut Writer<'_, Crowds>,
    id: EntityId,
    now: Option<(&str, Target)>,
) {
    let same = now.as_ref().is_some_and(|(world, target)| {
        places.get(&id).is_some_and(|(at, west)| {
            at == world && crowds.get(at).and_then(|c| c.get(id, *west)) == Some(target)
        })
    });
    if same {
        return;
    }
    take(places, crowds, id);
    if let Some((world, target)) = now {
        places.insert(id, (world.to_owned(), target.body.min.x));
        crowds
            .entry(world.to_owned())
            .or_default()
            .insert(id, target);
    }
}

/// The box of an entity of the table, if rays can hit it.
fn of_entity(entity: &Entity) -> Option<(&str, Target)> {
    let kind = entity.kind.info()?.name;
    let (width, height) = target_size(kind, entity)?;
    let target = Target {
        uuid: entity.uuid.as_u128(),
        kind,
        owner: entity.owner.clone(),
        player: None,
        body: entity.opened(Aabb::of_entity(entity.position.into(), width, height)),
    };
    Some((entity.world(), target))
}

impl State {
    pub(super) fn publish_targets(&mut self, changed: &[EntityId]) {
        if !self.worlds.wants_targets() {
            return;
        }
        let worlds = Arc::clone(&self.worlds);
        let mut targets = std::mem::take(&mut self.reads.targets);
        let all = (!targets.primed).then(|| self.all_entities());
        let changed = all.as_deref().unwrap_or(changed);
        targets.primed = true;
        let players = self.player_targets();
        worlds.update_targets(|crowds| {
            for &id in changed {
                let now = self.entities.all.get(&id).and_then(of_entity);
                put(&mut targets.entities, crowds, id, now);
            }
            let gone: Vec<EntityId> = targets
                .players
                .keys()
                .filter(|&id| !players.contains_key(id))
                .copied()
                .collect();
            for id in gone {
                take(&mut targets.players, crowds, id);
            }
            for (&id, (world, target)) in &players {
                put(
                    &mut targets.players,
                    crowds,
                    id,
                    Some((world, target.clone())),
                );
            }
            debug_assert!(
                **crowds == self.all_targets(&players),
                "a change was not published"
            );
        });
        self.reads.targets = targets;
    }

    /// The boxes of the players that rays can hit, by their entities.
    fn player_targets(&self) -> BTreeMap<EntityId, (String, Target)> {
        let players = self.players.iter();
        players
            .filter_map(|(&uuid, &id)| Some((id, self.player_target(uuid, id)?)))
            .collect()
    }

    fn player_target(&self, uuid: Uuid, id: EntityId) -> Option<(String, Target)> {
        let world = self.members.get(&id)?;
        if self.mode_of(id) == GameMode::Spectator || self.deaths.is_dead(id) {
            return None;
        }
        let (_, body, _) = self.box_of(id)?;
        let target = Target {
            uuid: uuid.as_u128(),
            kind: "player",
            owner: None,
            player: Some(self.handles.ensure(id)),
            body,
        };
        Some((world.clone(), target))
    }

    /// Every box, built from nothing: what the published crowds must hold.
    fn all_targets(&self, players: &BTreeMap<EntityId, (String, Target)>) -> Crowds {
        let mut all = Crowds::new();
        for (&id, entity) in &self.entities.all {
            if let Some((world, target)) = of_entity(entity) {
                all.entry(world.to_owned()).or_default().insert(id, target);
            }
        }
        for (&id, (world, target)) in players {
            all.entry(world.clone())
                .or_default()
                .insert(id, target.clone());
        }
        all
    }
}
