//! The two ends of a leash: what can be led, who can hold it, and how long it can be.

use super::{KNOT_HEIGHT, KNOT_WIDTH};
use crate::kernel::entities::sizes::living_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The box of a player, standing.
const PLAYER_WIDTH: f64 = 0.6;
const PLAYER_HEIGHT: f64 = 1.8;

/// Where the holder of a leash is.
#[derive(Debug, Clone, Copy)]
pub(super) struct End {
    pub(super) feet: [f64; 3],
    pub(super) width: f64,
    pub(super) height: f64,
}

impl State {
    /// The feet of the holder, if it can still hold a leash in `world`.
    pub(crate) fn holder_feet(&self, holder: EntityId, world: &str) -> Option<[f64; 3]> {
        self.holder(holder, world).map(|end| end.feet)
    }

    pub(super) fn holder(&self, holder: EntityId, world: &str) -> Option<End> {
        if self.entities.knots.contains(&holder) {
            let knot = self.entities.all.get(&holder)?;
            return (knot.world() == world).then_some(End {
                feet: knot.position,
                width: KNOT_WIDTH,
                height: KNOT_HEIGHT,
            });
        }
        let Some(member) = self.members.get(&holder) else {
            // A mob or a boat.
            let t = self.tether(holder).filter(|t| t.world == world)?;
            let (width, height) = self.leashable(holder)?;
            return Some(End {
                feet: t.position,
                width,
                height,
            });
        };
        if member != world || self.deaths.is_dead(holder) {
            return None;
        }
        let at = self.activity.positions.get(&holder)?;
        Some(End {
            feet: [at.x, at.y, at.z],
            width: PLAYER_WIDTH,
            height: PLAYER_HEIGHT,
        })
    }

    /// The length past which the leash of `mob` breaks, and that past which it pulls, less
    /// the widths of both ends. A ghast has a longer leash.
    pub(super) fn leash_limits(&self, mob: EntityId) -> (f64, f64) {
        if self.is_ghast(mob) {
            (16.0, 10.0)
        } else {
            (12.0, 6.0)
        }
    }

    pub(super) fn is_ghast(&self, id: EntityId) -> bool {
        let kind = self.entities.all.get(&id).and_then(|e| e.kind.info());
        kind.is_some_and(|k| matches!(k.name, "ghast" | "happy_ghast"))
    }

    /// The distance between the middles of the boxes of a leashed thing and a holder.
    pub(super) fn leash_length(&self, mob: EntityId, holder: EntityId) -> Option<f64> {
        let mob = self.tether(mob)?;
        let end = self.holder(holder, &mob.world)?;
        let mut from = mob.position;
        let mut to = end.feet;
        from[1] += mob.height / 2.0;
        to[1] += end.height / 2.0;
        Some(
            (0..3)
                .map(|i| (to[i] - from[i]).powi(2))
                .sum::<f64>()
                .sqrt(),
        )
    }

    /// The width and height of what can be led: a boat, or one of the vanilla mobs that
    /// act.
    pub(super) fn leashable(&self, mob: EntityId) -> Option<(f64, f64)> {
        let Some(e) = self.entities.all.get(&mob) else {
            return self.tether(mob).map(|boat| (boat.width, boat.height));
        };
        if !e.has_body() || e.wounds.is_dying() {
            return None;
        }
        let kind = e.kind.info()?.name;
        // A plugin's mob with a body is led whatever it looks like.
        let mobs = self.chunks.get(e.world())?.providers.mobs.as_ref();
        let leashes = e.body.is_some() || mobs.is_some_and(|m| m.leashes(kind));
        let (width, height, _) = living_size(kind).filter(|_| leashes)?;
        let scale = if e.life.is_baby() { 0.5 } else { 1.0 };
        Some((f64::from(width) * scale, f64::from(height) * scale))
    }
}
