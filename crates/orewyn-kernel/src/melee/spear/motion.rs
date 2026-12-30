//! How far each one that a spear has to do with went in the last tick.

use std::collections::BTreeMap;

use orewyn_shared::world::physics::Aabb;

use crate::kernel::boat::drive::TOO_FAST;
use crate::kernel::combat::Effect;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How far around a charging player the positions are kept, past the reach of a spear.
const AROUND: f64 = 12.0;

/// Where the entities and vehicles around a charging player were a tick ago.
pub(super) type Seen = BTreeMap<EntityId, [f64; 3]>;

impl State {
    /// Follows a move for the fall, the speed that a swing reads and the way of a spear.
    pub(crate) fn melee_moved(
        &mut self,
        player: EntityId,
        from: [f64; 3],
        to: [f64; 3],
        ground: bool,
    ) {
        // A rider's own move says nothing: its vehicle's does.
        if self.entities.riding.vehicle_of(player).is_none() {
            self.note_motion(player, from, to);
        }
        let fighter = self.fighter(player);
        fighter.speed_sq = (to[0] - from[0]).powi(2) + (to[2] - from[2]).powi(2);
        let falls = !fighter.living.has(Effect::SlowFalling);
        fighter.peak = (!ground && falls).then(|| fighter.peak.unwrap_or(from[1]).max(to[1]));
    }

    /// Keeps the way of a move of a player or of the vehicle that it steers.
    pub(crate) fn note_motion(&mut self, player: EntityId, from: [f64; 3], to: [f64; 3]) {
        let tick = self.tick;
        let way: [f64; 3] = std::array::from_fn(|a| to[a] - from[a]);
        // As vanilla, which refuses a farther move: without physics nothing else does here.
        let far = way.iter().map(|v| v * v).sum::<f64>();
        let kept = if far <= TOO_FAST { way } else { [0.0; 3] };
        self.fighter(player).spear.motion = (kept, tick);
    }

    /// The blocks that a player went with its last move. None once it moved no more: the
    /// packets of a move may miss one tick.
    fn motion_of(&self, player: EntityId) -> [f64; 3] {
        let last = self.melee.fighters.get(&player).map(|f| f.spear.motion);
        last.filter(|(_, tick)| self.tick.saturating_sub(*tick) <= 1)
            .map_or([0.0; 3], |(way, _)| way)
    }

    /// The blocks that `id` went in the last tick: a player by its last move, whatever rides
    /// by its vehicle, unless it steers that, and the rest by where `seen` had it.
    pub(super) fn way_of(&self, id: EntityId, seen: &Seen) -> [f64; 3] {
        let player = self.members.contains_key(&id);
        let entity = self.entities.all.get(&id);
        let vehicle = self.entities.riding.vehicle_of(id);
        if let Some(vehicle) = vehicle.or_else(|| entity.and_then(|e| e.vehicle))
            && !(player && self.ride_of(id).is_some_and(|r| r.steering))
        {
            return self.way_of(vehicle, seen);
        }
        if player {
            return self.motion_of(id);
        }
        match (self.spot_of(id), seen.get(&id)) {
            (Some(now), Some(before)) => std::array::from_fn(|a| now[a] - before[a]),
            _ => entity.map_or([0.0; 3], |e| e.velocity),
        }
    }

    /// Where an entity or a vehicle is.
    fn spot_of(&self, id: EntityId) -> Option<[f64; 3]> {
        let entity = self.entities.all.get(&id).map(|e| e.position);
        entity.or_else(|| self.entities.riding.hull(id).map(|hull| hull.position))
    }

    /// The places of what is around `player`, for the ways of the next tick.
    pub(super) fn places_around(&mut self, player: EntityId) -> Seen {
        let (Some((at, ..)), Some(world)) = (self.box_of(player), self.members.get(&player)) else {
            return Seen::new();
        };
        let at = at.block();
        let area = Aabb {
            min: at.map(|v| v - AROUND).into(),
            max: at.map(|v| v + AROUND).into(),
        };
        let mut near = self.entities.all.near(world, &area);
        let riders: Vec<EntityId> = near.iter().copied().chain(self.players_of(world)).collect();
        near.extend(
            riders
                .iter()
                .filter_map(|&r| self.entities.riding.vehicle_of(r)),
        );
        near.into_iter()
            .filter_map(|id| Some((id, self.spot_of(id)?)))
            .collect()
    }
}
