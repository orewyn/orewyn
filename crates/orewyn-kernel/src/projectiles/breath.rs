//! The fireball of the ender dragon, as vanilla's `DragonFireball`: it hurts nobody itself and
//! leaves a cloud of breath that does
//! ([ADR-2877](../../../../docs/adr/ADR-2877-dragon-fireballs.md)).

use std::collections::BTreeMap;

use orewyn_shared::world::physics::Aabb;

use super::Shot;
use super::cloud::Cloud;
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Effect, EffectInstance, GameMode};

/// Vanilla's numbers of the cloud: it grows from the first radius to the last.
const WAIT: u32 = 20;
const DURATION: i32 = 600;
const AGAIN: u32 = 20;
const START_RADIUS: f32 = 3.0;
const END_RADIUS: f32 = 7.0;
/// The cloud starts on one who is within this of the hit, this far to the sides and up.
const NEAR: f64 = 4.0;
const ASIDE: f64 = 4.0;
const UP: f64 = 2.0;
/// The size of the fireball.
const SIZE: f64 = 1.0;
/// The level event with which clients show the burst and play its sound.
const BURST: i32 = 2006;

impl State {
    /// Leaves the cloud where the fireball `id` met something.
    pub(super) fn dragon_fireball_hit(&mut self, id: EntityId, shot: &Shot) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        self.remove_entity(id);
        let hit = shot.flight.position;
        let at = self.one_near(&world, hit).unwrap_or(hit);
        #[expect(clippy::cast_precision_loss, reason = "600 ticks")]
        let ticks = DURATION as f32;
        let cloud = Cloud {
            owner: shot.owner,
            thrower: shot.thrower,
            effects: vec![EffectInstance::new(Effect::InstantDamage, 1, 1)],
            color: 0,
            breath: true,
            age: 0,
            wait: WAIT,
            duration: DURATION,
            again: AGAIN,
            radius: START_RADIUS,
            radius_per_tick: (END_RADIUS - START_RADIUS) / ticks,
            radius_on_use: 0.0,
            victims: BTreeMap::new(),
        };
        self.add_cloud(&world, at, cloud);
        let pos = crate::kernel::vehicle::block_of(at);
        self.level_event(&world, pos, BURST, 1);
    }

    /// Where a player or a mob near `hit` stands.
    fn one_near(&mut self, world: &str, hit: [f64; 3]) -> Option<[f64; 3]> {
        let body = Aabb::of_entity(hit.into(), SIZE + 2.0 * ASIDE, SIZE + 2.0 * UP);
        let body = body.moved([0.0, -UP, 0.0].into());
        let close = |at: &[f64; 3]| {
            let apart: f64 = (0..3).map(|a| (at[a] - hit[a]).powi(2)).sum();
            apart < NEAR * NEAR
        };
        let player = self.players.values().copied().find_map(|p| {
            let there = self.player_box(world, p)?;
            let at = self.activity.positions.get(&p)?.block();
            let may = self.mode_of(p) != GameMode::Spectator && !self.deaths.is_dead(p);
            (may && body.intersects(&there) && close(&at)).then_some(at)
        });
        player.or_else(|| {
            let near = self.entities.all.near(world, &body);
            near.into_iter().find_map(|id| {
                let e = self.entities.all.get(&id)?;
                let (at, _) = (e.position, mob_size(e)?);
                (self.mob_at(id).is_some() && close(&at)).then_some(at)
            })
        })
    }
}
