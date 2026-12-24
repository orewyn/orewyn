//! A player as the locator bar sees it, and how much a client is told about it: vanilla's
//! `WaypointTransmitter`.

use crate::model::{GameMode, WaypointOp, WaypointTarget};
use orewyn_shared::world::ChunkPos;

use crate::kernel::tracking::scene::Player;

/// Farther than this, a client is told only the direction.
const REALLY_FAR: f64 = 332.0;
/// The turn that moves a direction: vanilla's half degree.
const TURN: f32 = 0.008_726_646;

/// A player as the locator bar sees it.
pub(super) struct Beacon<'a> {
    pub(super) player: &'a Player,
    pub(super) position: [f64; 3],
    pub(super) block: [i32; 3],
    pub(super) chunk: ChunkPos,
    /// Whether others may see it.
    pub(super) transmits: bool,
}

impl Beacon<'_> {
    pub(super) fn spectates(&self) -> bool {
        self.player.mode == GameMode::Spectator
    }

    /// Whether this client has the chunk in view, without the ring of neighbours.
    fn in_view(&self, chunk: ChunkPos, view: i64) -> bool {
        let beyond = |a: i32, b: i32| (i64::from(a) - i64::from(b)).abs().saturating_sub(1).max(0);
        let (x, z) = (beyond(chunk.x, self.chunk.x), beyond(chunk.z, self.chunk.z));
        x.saturating_mul(x).saturating_add(z.saturating_mul(z)) < view * view
    }

    /// The direction from a source, as vanilla measures it.
    fn angle_from(&self, source: &Beacon) -> f32 {
        let x = self.position[0] - source.position[0];
        let z = self.position[2] - source.position[2];
        // The difference turned by 90 degrees.
        #[allow(clippy::cast_possible_truncation, reason = "an angle")]
        let angle = x.atan2(-z) as f32;
        angle
    }

    /// Where a client that starts to see the source is told it is.
    pub(super) fn target_of(&self, source: &Beacon, view: i64) -> WaypointTarget {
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
        source: &Beacon,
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
