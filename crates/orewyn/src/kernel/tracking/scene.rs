//! What the trackers are given this tick: the entities and watchers of each world.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::model::GameMode;
use uuid::Uuid;

use super::Body;
use super::source::Source;
use crate::kernel::entity_tracking::{EntityKind, Flags, Tracked, Watcher};
use crate::kernel::falling::Fallers;
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

pub(super) struct Player {
    pub entity: EntityId,
    pub uuid: Uuid,
    pub world: String,
    pub position: Position,
    pub mode: GameMode,
    pub body: Body,
}

/// The inputs of one world's tracker.
#[derive(Default)]
pub(super) struct Scene {
    pub entities: Vec<Tracked>,
    pub sources: BTreeMap<EntityId, Source>,
    pub watchers: Vec<Watcher>,
    /// Spectators, whom only spectators see.
    pub hidden: BTreeSet<EntityId>,
}

impl Scene {
    pub(super) fn add(&mut self, input: Tracked, source: Source) {
        self.sources.insert(input.id, source);
        self.entities.push(input);
    }
}

pub(super) fn input(id: EntityId, kind: &str, position: [f64; 3]) -> Tracked {
    Tracked {
        id,
        // Every name here is a vanilla type; an unknown one would never be shown.
        kind: EntityKind::by_name(kind).unwrap_or(EntityKind(u16::MAX)),
        position,
        yaw: 0.0,
        pitch: 0.0,
        head_yaw: 0.0,
        velocity: [0.0; 3],
        passenger_range: 0,
        flags: Flags::default(),
    }
}

pub(super) fn turned(mut input: Tracked, yaw: f32, pitch: f32) -> Tracked {
    (input.yaw, input.pitch, input.head_yaw) = (yaw, pitch, yaw);
    input
}

fn flags(on_ground: bool) -> Flags {
    if on_ground {
        Flags::ON_GROUND
    } else {
        Flags::default()
    }
}

impl State {
    pub(super) fn tracked_players(&mut self) -> Vec<Player> {
        let mut players: Vec<Player> = self
            .players
            .iter()
            .filter_map(|(uuid, &entity)| {
                Some(Player {
                    entity,
                    uuid: *uuid,
                    world: self.members.get(&entity)?.clone(),
                    position: self.parts.positions.get(&entity).copied()?,
                    mode: self
                        .worlds
                        .client_of(entity)
                        .map(|c| c.mode)
                        .unwrap_or_default(),
                    body: self.bodies.get(&entity).copied().unwrap_or_default(),
                })
            })
            .collect();
        players.sort_by_key(|p| p.entity);
        players
    }

    /// The scene of each world that has entities or had them in the last tick.
    pub(super) fn scenes(&mut self, players: &[Player]) -> BTreeMap<String, Scene> {
        let mut scenes: BTreeMap<String, Scene> = self
            .tracking
            .trackers
            .keys()
            .map(|w| (w.clone(), Scene::default()))
            .collect();
        self.add_players(players, &mut scenes);
        self.add_npcs(players, &mut scenes);
        self.add_falls(&mut scenes);
        self.add_placed(&mut scenes);
        self.add_others(&mut scenes);
        self.mark_stances(&mut scenes);
        for scene in scenes.values_mut() {
            scene.entities.sort_by_key(|e| e.id);
        }
        scenes
    }

    fn add_players(&self, players: &[Player], scenes: &mut BTreeMap<String, Scene>) {
        let view = self.player_settings.view_distance.clamp(2, 32);
        let view_distance = u8::try_from(view).unwrap_or(32);
        for p in players {
            let scene = scenes.entry(p.world.clone()).or_default();
            // For one tick after a respawn the tracker forgets the player, both ways.
            if self.deaths.is_revived(p.entity) {
                continue;
            }
            let position = p.position.block();
            scene.watchers.push(Watcher {
                id: p.entity,
                position,
                view_distance,
            });
            if p.mode == GameMode::Spectator {
                scene.hidden.insert(p.entity);
            }
            if self.deaths.is_gone(p.entity, self.tick) {
                continue;
            }
            let mut i = turned(
                input(p.entity, "player", position),
                p.position.yaw,
                p.position.pitch,
            );
            i.flags = flags(p.body.on_ground);
            scene.add(i, Source::Player(p.uuid, p.body.stance));
        }
    }

    /// Only worlds with a player have anyone to show their NPCs to.
    fn add_npcs(&mut self, players: &[Player], scenes: &mut BTreeMap<String, Scene>) {
        let worlds: BTreeSet<&str> = players.iter().map(|p| p.world.as_str()).collect();
        let mut kept = BTreeMap::new();
        for world in worlds {
            let scene = scenes.entry(world.to_owned()).or_default();
            for (uuid, npc) in self.npcs.of(world) {
                let old = self.tracking.npcs.get(uuid);
                let id = match old.filter(|(_, look)| *look == npc.look) {
                    Some(&(id, _)) => id,
                    None => self.store.reserve(),
                };
                kept.insert(*uuid, (id, Arc::clone(&npc.look)));
                let [yaw, pitch] = npc.rotation;
                let mut i = turned(input(id, "player", npc.position), yaw, pitch);
                i.flags = Flags::ON_GROUND;
                scene.add(i, Source::Npc(*uuid, npc.clone()));
            }
        }
        self.tracking.npcs = kept;
    }

    fn add_falls(&mut self, scenes: &mut BTreeMap<String, Scene>) {
        let mut kept = BTreeMap::new();
        for (world, chunks) in &self.chunks {
            for (number, f) in chunks.falls.iter() {
                let key = (world.clone(), number);
                let id = self.tracking.falls.get(&key).copied();
                let id = id.unwrap_or_else(|| self.store.reserve());
                kept.insert(key, id);
                let uuid = Fallers::uuid(world, number);
                let (kind, source) = Source::in_the_air(uuid, f.state, f.fuse);
                let mut i = input(id, kind, f.position);
                i.velocity = f.velocity;
                scenes.entry(world.clone()).or_default().add(i, source);
            }
        }
        self.tracking.falls = kept;
    }

    fn add_others(&mut self, scenes: &mut BTreeMap<String, Scene>) {
        let seats: Vec<(EntityId, [f64; 3])> = self
            .entities
            .all
            .values()
            .flat_map(|v| v.riders.iter().map(move |&r| (r, v.position)))
            .collect();
        for (rider, position) in seats {
            if let Some(e) = self.entities.all.get_mut(&rider) {
                e.position = position;
            }
        }
        let ranges: Vec<u16> = self
            .entities
            .all
            .keys()
            .map(|&id| self.entities.rider_range(id))
            .collect();
        for ((&id, e), passenger_range) in self.entities.all.iter_mut().zip(ranges) {
            let [yaw, pitch] = e.rotation;
            let mut i = turned(input(id, "", e.position), yaw, pitch);
            i.kind = e.kind;
            i.velocity = e.velocity;
            i.passenger_range = passenger_range;
            i.flags = flags(e.on_ground);
            if e.vehicle.is_some() {
                i.flags = i.flags | Flags::RIDING;
            }
            if !e.changed.is_empty() {
                i.flags = i.flags | Flags::METADATA;
            }
            if std::mem::take(&mut e.pushed) {
                i.flags = i.flags | Flags::SYNC_VELOCITY;
            }
            scenes
                .entry(e.world.clone())
                .or_default()
                .add(i, Source::Entity);
        }
    }

    /// Flags the players and NPCs whose stance changed.
    fn mark_stances(&mut self, scenes: &mut BTreeMap<String, Scene>) {
        let mut now = BTreeMap::new();
        for scene in scenes.values_mut() {
            for i in &mut scene.entities {
                let Some(stance) = scene.sources.get(&i.id).and_then(Source::stance) else {
                    continue;
                };
                if self
                    .tracking
                    .stances
                    .get(&i.id)
                    .is_some_and(|&s| s != stance)
                {
                    i.flags = i.flags | Flags::METADATA;
                }
                now.insert(i.id, stance);
            }
        }
        self.tracking.stances = now;
    }
}
