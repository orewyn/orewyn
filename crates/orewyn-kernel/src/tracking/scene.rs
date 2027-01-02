//! What the trackers are given this tick: the entities and watchers of each world.

use crate::kernel::entities::Role;
use std::collections::{BTreeMap, BTreeSet};

use crate::model::GameMode;
use uuid::Uuid;

use super::Body;
use super::source::Source;
use crate::kernel::entity_tracking::{EntityKind, Flags, Tracked, Watcher};
use crate::kernel::grid::Columns;
use crate::kernel::region::Position;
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
                    position: self.activity.positions.get(&entity).copied()?,
                    mode: self.worlds.with_row(entity, |c| c.mode).unwrap_or_default(),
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
        self.add_carts(&mut scenes);
        self.add_boats(&mut scenes);
        self.add_placed(&mut scenes);
        self.add_others(&mut scenes);
        self.mark_stances(&mut scenes);
        for scene in scenes.values_mut() {
            scene.entities.sort_by_key(|e| e.id);
        }
        scenes
    }

    fn add_players(&self, players: &[Player], scenes: &mut BTreeMap<String, Scene>) {
        for p in players {
            let view = self.play.views.other(p.entity);
            let view = view.unwrap_or(self.player_settings.view_distance);
            let view_distance = u8::try_from(view.clamp(2, 32)).unwrap_or(32);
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
            if self.entities.riding.vehicle_of(p.entity).is_some() {
                i.flags = i.flags | Flags::RIDING;
            }
            scene.add(i, Source::Player(p.uuid, p.body.stance));
        }
    }

    fn add_others(&mut self, scenes: &mut BTreeMap<String, Scene>) {
        let ridden = self.entities.all.with(Role::Ridden);
        let seats: Vec<(EntityId, [f64; 3])> = ridden
            .iter()
            .filter_map(|id| self.entities.all.get(id))
            .flat_map(|v| v.riders.iter().map(move |&r| (r, v.position)))
            .collect();
        for (rider, position) in seats {
            if let Some(e) = self.entities.all.get_mut(&rider) {
                e.position = position;
            }
        }
        let ranges: BTreeMap<EntityId, u16> = ridden
            .iter()
            .map(|&id| (id, self.entities.rider_range(id)))
            .collect();
        // Only what a watcher may see: the rest is not tracked, whatever its number.
        let near: Vec<EntityId> = scenes
            .iter()
            .flat_map(|(world, scene)| {
                let watchers = scene.watchers.iter();
                let columns = Columns::around(watchers.map(|w| (w.position, w.view_distance)));
                self.entities.all.in_columns(world, &columns)
            })
            .collect();
        for id in near {
            let Some(e) = self.entities.all.get_mut_in_place(&id) else {
                continue;
            };
            let [yaw, pitch] = e.rotation;
            let mut i = turned(input(id, "", e.position), yaw, pitch);
            i.kind = e.kind;
            i.head_yaw = e.head.unwrap_or(yaw);
            i.velocity = e.velocity;
            i.passenger_range = ranges.get(&id).copied().unwrap_or(0);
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
            if std::mem::take(&mut e.needs_sync) {
                i.flags = i.flags | Flags::NEEDS_SYNC;
            }
            scenes
                .entry(e.world().clone())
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
