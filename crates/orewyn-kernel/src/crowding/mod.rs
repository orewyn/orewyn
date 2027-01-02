//! Mobs and players push each other apart, and too many in one place hurt, as vanilla does
//! ([ADR-0680](../../../../docs/adr/ADR-0680-mobs-and-players-crowd-in-one-step.md)).
//!
//! A client pushes its own player, so only mobs are moved here.
//!
//! Boats push by their own step (module `boat`).
//!
//! `ponytail:` boats and minecarts do not crowd, and a team's collision rule holds in
//! clients only. Upgrade path: give the carts and boats a [`pairs::Body`], and read the
//! teams of the server once it keeps them.

mod pairs;

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::game_rules::MAX_ENTITY_CRAMMING;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;

use self::pairs::{Body, Shove, shove};
use crate::kernel::entities::sizes::body_of;
use crate::kernel::entities::{Entity, Role};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// The damage of one tick of cramming.
const CRAMMING: f32 = 6.0;
/// The width of a player.
const PLAYER_WIDTH: f64 = 0.6;
/// The width and height of a player in a bed.
const SLEEPER: f64 = 0.2;

/// Whether an entity of the type `kind` takes part, with a body: armour stands, bats and
/// ender dragons push nothing and nothing pushes them.
pub(crate) fn crowds(kind: EntityKind) -> bool {
    let parts = |name| !matches!(name, "armor_stand" | "bat" | "ender_dragon");
    body_of(kind).is_some() && kind.info().is_some_and(|k| parts(k.name))
}

impl State {
    /// One tick of pushing and cramming, in each world.
    pub(crate) fn tick_crowding(&mut self) {
        let mut worlds: BTreeMap<&str, Vec<Body>> = BTreeMap::new();
        for id in self.entities.all.with(Role::Crowding) {
            if let Some((world, body)) = self.mob_crowding(id) {
                worlds.entry(world).or_default().push(body);
            }
        }
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            if let Some((world, body)) = self.player_crowding(player) {
                worlds.entry(world).or_default().push(body);
            }
        }
        let worlds: Vec<(String, Vec<Body>)> = worlds
            .into_iter()
            .map(|(world, bodies)| (world.to_owned(), bodies))
            .collect();
        for (world, bodies) in worlds {
            let max = self.rules_of(&world).int(MAX_ENTITY_CRAMMING);
            for (body, shoved) in bodies.iter().zip(shove(&bodies)) {
                self.shoved(body, shoved, max);
            }
        }
    }

    /// The body of a mob that lives and that a player keeps active.
    fn mob_crowding(&self, id: EntityId) -> Option<(&str, Body)> {
        let e = self.entities.all.get(&id)?;
        if !self.simulates(e) || e.wounds.is_dying() {
            return None;
        }
        let (width, height) = crate::kernel::entities::wounds::mob_size(e)?;
        let vehicle = e.vehicle.or_else(|| self.entities.riding.vehicle_of(id));
        // A world without physics holds its mobs where they are.
        let physics = self.chunks.get(e.world())?.providers.physics.is_some();
        let body = Body {
            id,
            position: e.position,
            bounds: Aabb::of_entity(e.position.into(), width, height),
            solid: !self.climbs(e),
            // Its vehicle carries a rider; one without physics is held where it is.
            moves: physics && e.living.is_some() && vehicle.is_none(),
            carries: !e.riders.is_empty() || !self.entities.riding.riders(id).is_empty(),
            vehicle,
        };
        Some((e.world(), body))
    }

    fn player_crowding(&self, player: EntityId) -> Option<(&str, Body)> {
        if self.deaths.is_dead(player) || self.mode_of(player) == GameMode::Spectator {
            return None;
        }
        let world = self.members.get(&player)?;
        let p = self.activity.positions.get(&player)?;
        let position = [p.x, p.y, p.z];
        let (width, height) = if self.rest.is_asleep(player) {
            (SLEEPER, SLEEPER)
        } else {
            (PLAYER_WIDTH, self.player_height(player))
        };
        let body = Body {
            id: player,
            position,
            bounds: Aabb::of_entity(position.into(), width, height),
            solid: !self.climbable_block(world, position),
            moves: false,
            carries: !self.entities.riding.riders(player).is_empty(),
            vehicle: self.entities.riding.vehicle_of(player),
        };
        Some((world, body))
    }

    /// A mob on a ladder or a vine, or a spider on a wall.
    fn climbs(&self, e: &Entity) -> bool {
        let spider = e.kind.info().is_some_and(|k| k.name.ends_with("spider"));
        let on_wall = spider && e.living.as_ref().is_some_and(|body| body.wall);
        on_wall || self.climbable_block(e.world(), e.position)
    }

    pub(crate) fn climbable_block(&self, world: &str, [x, y, z]: [f64; 3]) -> bool {
        #[expect(clippy::cast_possible_truncation, reason = "a block of a world")]
        let block = [x, y, z].map(|v| v.floor() as i32);
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let physics = chunks.providers.physics.as_deref();
        let state = chunks.state(block);
        physics.zip(state).is_some_and(|(p, s)| p.climbable(s))
    }

    /// Hurts a crammed body and speeds up a pushed one.
    fn shoved(&mut self, body: &Body, shoved: Shove, max: i32) {
        let room = usize::try_from(max).ok().filter(|&m| m > 0);
        // One tick in four, as vanilla draws it.
        let drawn = || {
            TickRandom::new(&[self.tick, body.id.0])
                .next_u64()
                .is_multiple_of(4)
        };
        if room.is_some_and(|m| shoved.crowd >= m) && drawn() {
            self.cram(body.id);
        }
        if shoved.push[0].abs() + shoved.push[1].abs() <= 0.0 {
            return;
        }
        if let Some(e) = self.entities.all.get_mut(&body.id) {
            e.velocity[0] += shoved.push[0];
            e.velocity[2] += shoved.push[1];
        }
    }

    fn cram(&mut self, id: EntityId) {
        if self.entities.all.get(&id).is_some() {
            if let Some(data) = self.player_settings.combat.clone() {
                self.hurt_mob(&data, id, "cramming", CRAMMING);
            }
        } else if self.mode_of(id) != GameMode::Creative {
            self.harm(id, "cramming", CRAMMING);
        }
    }
}
