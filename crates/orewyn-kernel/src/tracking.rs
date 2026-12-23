//! Players see players ([ADR 0200](../../../docs/adr/0200-player-visibility-and-game-modes.md)).
//! Once a tick, after the changes of the tick, each client hears what changed
//! in the tab list and among the players in its view.
//!
//! `ponytail:` players only, sent from the tick thread, with one full position
//! for each move. Upgrade path: entity tracking of 0.3.0, which replaces the
//! `View` with tracked entities of any kind.

use std::collections::BTreeMap;

use orewyn_model::{GameMode, PlayerCommand, Stance, Tracked};
use uuid::Uuid;

use orewyn_world::physics::BlockReader as _;

use crate::partition::Position;
use crate::store::EntityId;
use crate::tick::State;

/// What the kernel keeps about each player's body.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Body {
    pub stance: Stance,
    /// What the last move packet said.
    pub on_ground: bool,
}

/// What one client knows about the others.
#[derive(Debug, Default)]
struct View {
    world: String,
    listed: BTreeMap<EntityId, (Uuid, GameMode)>,
    listed_at: u64,
    shown: BTreeMap<EntityId, Shown>,
    npcs: crate::npcs::Shown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown {
    uuid: Uuid,
    position: Position,
    stance: Stance,
}

#[derive(Debug, Default)]
pub(crate) struct Tracking {
    views: BTreeMap<EntityId, View>,
    roster: Vec<(EntityId, Uuid, GameMode)>,
    /// Rises when the roster changes.
    version: u64,
}

struct Player {
    entity: EntityId,
    uuid: Uuid,
    world: String,
    position: Position,
    mode: GameMode,
    body: Body,
}

type Cell = (i64, i64);
#[allow(clippy::cast_possible_truncation, reason = "a grid cell; saturates")]
fn cell(p: &Position, size: f64) -> Cell {
    ((p.x / size).floor() as i64, (p.z / size).floor() as i64)
}

/// Vanilla hides spectators from everyone but spectators.
fn sees(viewer: &Player, other: &Player, range: f64) -> bool {
    let (dx, dz) = (
        viewer.position.x - other.position.x,
        viewer.position.z - other.position.z,
    );
    viewer.entity != other.entity
        && (viewer.mode == GameMode::Spectator || other.mode != GameMode::Spectator)
        && dx.mul_add(dx, dz * dz) <= range * range
}

fn shown(p: &Player) -> Shown {
    Shown {
        uuid: p.uuid,
        position: p.position,
        stance: p.body.stance,
    }
}

/// The tab list changes of one viewer.
fn relist(view: &mut View, me: EntityId, tracking: &Tracking, out: &mut Vec<Tracked>) {
    if view.listed_at == tracking.version {
        return;
    }
    view.listed_at = tracking.version;
    let now: BTreeMap<EntityId, (Uuid, GameMode)> = tracking
        .roster
        .iter()
        .filter(|(e, ..)| *e != me)
        .map(|(e, u, m)| (*e, (*u, *m)))
        .collect();
    for (e, (uuid, _)) in &view.listed {
        if !now.contains_key(e) {
            out.push(Tracked::Unlist(*uuid));
        }
    }
    for (e, &(uuid, mode)) in &now {
        if view.listed.get(e) != Some(&(uuid, mode)) {
            out.push(Tracked::List { uuid, mode });
        }
    }
    view.listed = now;
}

/// The changes among the players in view.
fn follow(view: &mut View, visible: &[&Player], out: &mut Vec<Tracked>) {
    let next: BTreeMap<EntityId, &Player> = visible.iter().map(|p| (p.entity, *p)).collect();
    view.shown.retain(|e, old| {
        let stays = next.contains_key(e);
        if !stays {
            out.push(Tracked::Despawn(old.uuid));
        }
        stays
    });
    for (e, p) in next {
        let new = shown(p);
        let position = p.position.block();
        let rotation = [p.position.yaw, p.position.pitch];
        match view.shown.insert(e, new) {
            None => out.push(Tracked::Spawn {
                uuid: p.uuid,
                position,
                rotation,
                stance: new.stance,
            }),
            Some(old) => {
                if old.position != new.position {
                    out.push(Tracked::Move {
                        uuid: p.uuid,
                        position,
                        rotation,
                        on_ground: p.body.on_ground,
                    });
                }
                if old.stance != new.stance {
                    out.push(Tracked::Stance {
                        uuid: p.uuid,
                        stance: new.stance,
                    });
                }
            }
        }
    }
}

impl State {
    /// Sprinting with the feet in water is swimming.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a block coordinate; saturates"
    )]
    fn swims(&self, player: EntityId, p: &Position) -> bool {
        self.physics_of(player).is_some_and(|physics| {
            let [x, y, z] = p.block().map(|v| v.floor() as i32);
            self.loaded(player)
                .block(x, y, z)
                .is_some_and(|s| physics.is_water(s))
        })
    }

    /// Tells a player's own client its stance. The client starts and keeps a
    /// glide by itself, so only this ends one.
    pub(crate) fn resend_stance(&mut self, player: EntityId) {
        let stance = self.body(player).stance;
        let uuid = self.players.iter().find(|(_, e)| **e == player);
        if let Some((&uuid, _)) = uuid {
            let change = Tracked::Stance { uuid, stance };
            self.send_command(player, PlayerCommand::Others(vec![change]));
        }
    }

    fn update_swimming(&mut self) {
        let swimming: Vec<(EntityId, bool)> = self
            .bodies
            .iter()
            .filter_map(|(&e, body)| {
                let p = self.parts.positions.get(&e)?;
                Some((e, body.stance.sprinting && self.swims(e, p)))
            })
            .collect();
        for (entity, swims) in swimming {
            self.body(entity).stance.swimming = swims;
        }
    }

    fn tracked_players(&mut self) -> Vec<Player> {
        self.players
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
            .collect()
    }

    /// Tells each client what changed about the other players.
    pub(crate) fn track_players(&mut self) {
        self.update_swimming();
        let players = self.tracked_players();
        let range = f64::from(self.player_settings.view_distance.clamp(2, 32)) * 16.0;
        let roster: Vec<_> = players.iter().map(|p| (p.entity, p.uuid, p.mode)).collect();
        if roster != self.tracking.roster {
            self.tracking.roster = roster;
            self.tracking.version += 1;
        }
        let mut grid: BTreeMap<(&str, Cell), Vec<&Player>> = BTreeMap::new();
        for p in &players {
            let at = (p.world.as_str(), cell(&p.position, range));
            grid.entry(at).or_default().push(p);
        }
        let mut views = std::mem::take(&mut self.tracking.views);
        views.retain(|e, _| players.iter().any(|p| p.entity == *e));
        let mut commands = Vec::new();
        for me in &players {
            let view = views.entry(me.entity).or_default();
            if view.world != me.world {
                // The respawn of a world change made the client forget them all.
                view.world.clone_from(&me.world);
                view.shown.clear();
                view.npcs.clear();
            }
            let mut out = Vec::new();
            relist(view, me.entity, &self.tracking, &mut out);
            let (cx, cz) = cell(&me.position, range);
            let visible: Vec<&Player> = (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dz| (cx + dx, cz + dz)))
                .filter_map(|c| grid.get(&(me.world.as_str(), c)))
                .flatten()
                .copied()
                .filter(|other| sees(me, other, range))
                .collect();
            follow(view, &visible, &mut out);
            let (world, at) = (&me.world, &me.position);
            self.npcs.follow(&mut view.npcs, world, at, range, &mut out);
            if !out.is_empty() {
                commands.push((me.entity, PlayerCommand::Others(out)));
            }
        }
        self.tracking.views = views;
        for (entity, command) in commands {
            self.send_command(entity, command);
        }
    }
}
