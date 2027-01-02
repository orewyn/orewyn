//! What a thrown thing can hit, and their boxes.

use orewyn_shared::world::physics::Aabb;

use super::Shot;
use crate::kernel::boat;
use crate::kernel::entities::{Entity, dragon, living_size};
use crate::kernel::minecart::{HEIGHT, WIDTH};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// The width and height of a player, standing and sneaking.
const PLAYER: f64 = 0.6;
const STANDING: f64 = 1.8;
const SNEAKING: f64 = 1.5;

impl State {
    /// The box of a player that a thing can hit.
    pub(crate) fn player_box(&self, world: &str, player: EntityId) -> Option<Aabb> {
        let there = self.members.get(&player).is_some_and(|w| w == world);
        let mode = self.worlds.with_row(player, |c| c.mode);
        let sneaking = self.bodies.get(&player).is_some_and(|b| b.stance.sneaking);
        let at = self.activity.positions.get(&player)?.block();
        let height = if sneaking { SNEAKING } else { STANDING };
        (there && mode != Some(GameMode::Spectator) && !self.deaths.is_dead(player))
            .then(|| Aabb::of_entity(at.into(), PLAYER, height))
    }

    /// The box of the player or mob `id` of `world` that a thing can hit.
    pub(super) fn body_box(&self, world: &str, id: EntityId) -> Option<Aabb> {
        let mob = || {
            let e = self.entities.all.get(&id).filter(|e| e.world() == world);
            e.and_then(mob_box)
        };
        self.player_box(world, id).or_else(mob)
    }

    /// The boats that a thing can hit, with their boxes.
    pub(crate) fn boat_boxes(&self, world: &str) -> impl Iterator<Item = (EntityId, Aabb)> {
        let boats = self.known_boats(world).into_iter();
        boats.map(|(id, at)| (id, Aabb::of_entity(at.into(), boat::WIDTH, boat::HEIGHT)))
    }

    /// Whether the thrower is still in the way that the thing is about to fly.
    pub(super) fn near_owner(&self, world: &str, shot: &Shot) -> bool {
        let owner = shot.owner.and_then(|o| self.body_box(world, o));
        let way = shot
            .flight
            .body()
            .expanded(shot.flight.velocity.into())
            .shrunk(-1.0);
        owner.is_some_and(|owner| way.intersects(&owner))
    }

    /// The players, mobs, carts, boats, shulker bullets, end crystals, stands, frames and paintings that
    /// the shot `flying` can hit, with their boxes.
    pub(super) fn in_the_way(
        &mut self,
        flying: EntityId,
        world: &str,
        shot: &Shot,
    ) -> Vec<(EntityId, Aabb)> {
        let near = self.entities.all.near(world, &shot.flight.way());
        // As in vanilla, arrows and tridents fly past whom their owner may not hurt.
        let mut met: Vec<EntityId> = self.players.values().copied().collect();
        if shot.arrow.is_some() {
            met.retain(|&p| !self.pvp_forbids(shot.owner, p, world));
        }
        let players = met.into_iter().filter_map(|p| {
            let own = shot.owner == Some(p) && !shot.left_owner;
            if own || shot.has_passed(p) {
                return None;
            }
            Some((p, self.player_box(world, p)?))
        });
        let bullets: Vec<(EntityId, Aabb)> = near
            .iter()
            .filter(|&&id| id != flying && !shot.has_passed(id))
            .filter_map(|&id| Some((id, self.bullet_box(id)?)))
            .collect();
        let mobs = near.into_iter().flat_map(|id| {
            let own = shot.owner == Some(id) && !shot.left_owner;
            let e = self.entities.all.get(&id);
            let e = e.filter(|_| !own && !shot.has_passed(id));
            // A dragon is met by its parts, never by the box of its type.
            let parts = e.filter(|e| !e.wounds.is_dying()).and_then(dragon::parts);
            let body = e.filter(|e| !dragon::is_dragon(e)).and_then(mob_box);
            let boxes = parts.into_iter().flatten().chain(body);
            boxes.map(move |body| (id, body))
        });
        let carts = self
            .known_carts(world)
            .into_iter()
            .filter(|&(id, _)| !shot.has_passed(id))
            .map(|(id, at)| (id, Aabb::of_entity(at.into(), WIDTH, HEIGHT)));
        // Nobody shoots what they sit in.
        let own = shot.owner.and_then(|o| self.entities.riding.vehicle_of(o));
        let boats = self
            .boat_boxes(world)
            .filter(|&(id, _)| !shot.has_passed(id) && own != Some(id));
        let crystals = self
            .crystal_boxes(world)
            .filter(|&(id, _)| !shot.has_passed(id));
        players
            .chain(mobs)
            .chain(carts)
            .chain(boats)
            .chain(crystals)
            .chain(bullets)
            .chain(
                self.hanging_boxes(world, shot.flight.way())
                    .into_iter()
                    .filter(|&(id, _)| !shot.has_passed(id)),
            )
            .collect()
    }
}

pub(crate) fn mob_box(e: &Entity) -> Option<Aabb> {
    // Nothing meets a body that falls over.
    if e.wounds.is_dying() {
        return None;
    }
    let (width, height) = if let Some(mover) = &e.living {
        let [height, ..] = mover.build.heights;
        (mover.build.width, height)
    } else {
        // One that does not walk, such as a blaze, has the size of its type.
        // `ponytail:` an armor stand is flown past. Upgrade path: arrows that break it.
        let kind = e.kind.info();
        let kind = kind.filter(|k| e.has_body() && k.name != "armor_stand")?;
        let (width, height, _) = living_size(kind.name)?;
        (width * e.scale(), height * e.scale())
    };
    Some(e.opened(Aabb::of_entity(
        e.position.into(),
        f64::from(width),
        f64::from(height),
    )))
}
