//! A player as the locator bar sees it, and how much a client is told about it: vanilla's
//! `WaypointTransmitter`.

use crate::model::{GameMode, Stance, WaypointOp, WaypointTarget};
use orewyn_shared::world::ChunkPos;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tracking::scene::Player;

/// What on the head takes a player off the bar.
// ponytail: by item, not by the item's attribute modifiers, which the instance does not
// read. Upgrade path: the `waypoint_transmit_range` attribute, once players have attributes.
const HIDING_HEADS: [&str; 8] = [
    "minecraft:carved_pumpkin",
    "minecraft:creeper_head",
    "minecraft:dragon_head",
    "minecraft:piglin_head",
    "minecraft:player_head",
    "minecraft:skeleton_skull",
    "minecraft:wither_skeleton_skull",
    "minecraft:zombie_head",
];

/// Farther than this, a client is told only the direction.
const REALLY_FAR: f64 = 332.0;
/// The turn that moves a direction: vanilla's half degree.
const TURN: f32 = 0.008_726_646;

/// A player as the locator bar sees it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Beacon {
    position: [f64; 3],
    block: [i32; 3],
    chunk: ChunkPos,
    pub(super) spectates: bool,
    /// Whether others may see it.
    pub(super) transmits: bool,
}

impl State {
    pub(super) fn beacon(&self, p: &Player) -> Beacon {
        let position = p.position.block();
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let block = position.map(|v| v.floor() as i32);
        Beacon {
            position,
            block,
            chunk: ChunkPos::of_block(block[0], block[2]),
            spectates: p.mode == GameMode::Spectator,
            transmits: self.transmits(p.entity, p.body.stance),
        }
    }

    /// Whether others may see a player on the bar.
    pub(super) fn transmits(&self, player: EntityId, stance: Stance) -> bool {
        // Only a body that crouches hides: not one that flies, swims or glides.
        let crouches =
            stance.sneaking && !stance.swimming && !stance.gliding && !self.worlds.flies(player);
        let head = self.tracking.bodies.head(player);
        let covered = head.is_some_and(|s| HIDING_HEADS.contains(&s.kind.name.as_str()));
        !crouches && !covered
    }
}

impl Beacon {
    /// Whether nothing that a target is worked out from differs, to the bit.
    pub(super) fn same(&self, other: &Self) -> bool {
        self.position.map(f64::to_bits) == other.position.map(f64::to_bits)
            && self.spectates == other.spectates
            && self.transmits == other.transmits
    }

    /// Whether a client that was told `target` may be told again although nobody changes: a
    /// chunk or a direction of a source whose chunk it has in view does not stay.
    pub(super) fn restless(&self, source: &Self, target: WaypointTarget, view: i64) -> bool {
        !matches!(target, WaypointTarget::Block(_)) && self.in_view(source.chunk, view)
    }

    /// Whether this client has the chunk in view, without the ring of neighbours.
    fn in_view(&self, chunk: ChunkPos, view: i64) -> bool {
        let beyond = |a: i32, b: i32| (i64::from(a) - i64::from(b)).abs().saturating_sub(1).max(0);
        let (x, z) = (beyond(chunk.x, self.chunk.x), beyond(chunk.z, self.chunk.z));
        x.saturating_mul(x).saturating_add(z.saturating_mul(z)) < view * view
    }

    /// The direction from a source, as vanilla measures it.
    fn angle_from(&self, source: &Self) -> f32 {
        let x = self.position[0] - source.position[0];
        let z = self.position[2] - source.position[2];
        // The difference turned by 90 degrees.
        #[allow(clippy::cast_possible_truncation, reason = "an angle")]
        let angle = x.atan2(-z) as f32;
        angle
    }

    /// Where a client that starts to see the source is told it is.
    pub(super) fn target_of(&self, source: &Self, view: i64) -> WaypointTarget {
        let squared: f64 = (0..3)
            .map(|i| (self.position[i] - source.position[i]).powi(2))
            .sum();
        if squared > REALLY_FAR * REALLY_FAR {
            WaypointTarget::Azimuth(self.angle_from(source))
        } else if self.in_view(source.chunk, view) {
            WaypointTarget::Block(source.block)
        } else {
            WaypointTarget::Chunk([source.chunk.x, source.chunk.z])
        }
    }

    /// What a client that was told `old` is told now: the same, a move, or anew.
    pub(super) fn next(
        &self,
        source: &Self,
        old: WaypointTarget,
        view: i64,
    ) -> (WaypointOp, WaypointTarget) {
        let fresh = self.target_of(source, view);
        let kept = match (old, fresh) {
            // Vanilla keeps a block while the source steps one block at a time, however far.
            (WaypointTarget::Block(a), _) => {
                let steps: i64 = (0..3)
                    .map(|i| (i64::from(a[i]) - i64::from(source.block[i])).abs())
                    .sum();
                (steps <= 1).then_some(WaypointTarget::Block(source.block))
            }
            (WaypointTarget::Chunk([x, z]), _) => {
                let near = x.abs_diff(source.chunk.x) <= 1 && z.abs_diff(source.chunk.z) <= 1;
                (near && !self.in_view(ChunkPos { x, z }, view))
                    .then_some(WaypointTarget::Chunk([source.chunk.x, source.chunk.z]))
            }
            (WaypointTarget::Azimuth(a), WaypointTarget::Azimuth(b)) => {
                let chunk_seen = self.in_view(source.chunk, view);
                (!chunk_seen).then_some(WaypointTarget::Azimuth(if (b - a).abs() > TURN {
                    b
                } else {
                    a
                }))
            }
            _ => None,
        };
        match kept {
            Some(target) => (WaypointOp::Update, target),
            None => (WaypointOp::Track, fresh),
        }
    }
}
