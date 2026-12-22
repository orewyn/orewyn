//! Movement validation, as vanilla does it
//! ([ADR 0199](../../../docs/adr/0199-movement-validation-behind-the-movement-event.md)).
//!
//! A world with a physics provider checks each move: too fast, or into a
//! block. A refused move sets the client back to the last accepted position.

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_model::{GameMode, Movement};
use loam_world::ChunkPos;
use loam_world::physics::{Aabb, BlockReader, Physics};

use crate::chunks::WorldChunks;
use crate::partition::Position;
use crate::store::EntityId;
use crate::tick::State;
use crate::worlds::ClientOp;

const WIDTH: f64 = 0.6;
/// The heights of a player: standing, sneaking, and swimming or gliding.
const HEIGHTS: [f64; 3] = [1.8, 1.5, 0.6];
const STEP: f64 = 0.6;
/// The square of the distance in blocks that one move packet may cover, on
/// foot and gliding.
const MAX_SQUARED: (f64, f64) = (100.0, 300.0);
/// The square of the horizontal distance by which the client's position may
/// differ from what the blocks allow.
const WRONG_SQUARED: f64 = 0.0625;

/// Where a player started this tick and how many moves it sent since.
pub(crate) type Moves = BTreeMap<EntityId, (Position, u32)>;

/// What becomes of a move.
pub(crate) enum Verdict {
    Accept,
    /// The blocks are not loaded: the move does not count, and the client is
    /// not corrected.
    Hold,
    Refuse(&'static str),
}

/// The blocks of the loaded chunks of a world.
pub(crate) struct Loaded<'a>(pub Option<&'a WorldChunks>);

impl BlockReader for Loaded<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.0?.full(ChunkPos::of_block(x, z))?.block(x, y, z)
    }
}

impl Loaded<'_> {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a block coordinate; saturates"
    )]
    fn holds(&self, [x, _, z]: [f64; 3]) -> bool {
        self.0.is_none_or(|chunks| {
            let at = ChunkPos::of_block(x.floor() as i32, z.floor() as i32);
            chunks.full(at).is_some()
        })
    }
}

impl State {
    /// The physics of the world that a player is in, if the world checks moves.
    pub(crate) fn physics_of(&self, player: EntityId) -> Option<Arc<dyn Physics>> {
        let world = self.members.get(&player)?;
        self.player_settings.physics.get(world).map(Arc::clone)
    }

    pub(crate) fn loaded(&self, player: EntityId) -> Loaded<'_> {
        Loaded(self.members.get(&player).and_then(|w| self.chunks.get(w)))
    }

    fn check(&mut self, player: EntityId, m: &Movement) -> Verdict {
        let (Some(to), Some(physics), Some(from)) = (
            m.position,
            self.physics_of(player),
            self.parts.positions.get(&player).copied(),
        ) else {
            return Verdict::Accept;
        };
        let body = self.bodies.get(&player).copied().unwrap_or_default();
        let (start, count) = self.moves.entry(player).or_insert((from, 0));
        *count += 1;
        // As vanilla, more than five packets in a tick count as five.
        let allowed = if body.stance.gliding {
            MAX_SQUARED.1
        } else {
            MAX_SQUARED.0
        } * f64::from((*count).min(5));
        let squared: f64 = to
            .iter()
            .zip(start.block())
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        if squared > allowed {
            return Verdict::Refuse("moved too quickly");
        }
        let mode = self.worlds.client_of(player).map(|c| c.mode);
        if mode == Some(GameMode::Spectator) {
            return Verdict::Accept;
        }
        let blocks = self.loaded(player);
        if !blocks.holds(from.block()) || !blocks.holds(to) {
            return Verdict::Hold;
        }
        let pose = usize::from(if body.stance.gliding || body.stance.swimming {
            2_u8
        } else {
            u8::from(body.stance.sneaking)
        });
        // The pose that fits: a player under a low ceiling crouches or crawls.
        let height = HEIGHTS
            .into_iter()
            .skip(pose)
            .find(|h| physics.is_free(&blocks, Aabb::of_entity(from.block(), WIDTH, *h)))
            .unwrap_or(HEIGHTS[2]);
        let old = Aabb::of_entity(from.block(), WIDTH, height);
        let new = Aabb::of_entity(to, WIDTH, height);
        let [fx, fy, fz] = from.block();
        let [x, y, z] = to;
        let motion = [x - fx, y - fy, z - fz];
        let [rx, _, rz] = physics.collide(&blocks, old, motion, STEP, body.on_ground);
        let (dx, dz) = (motion[0] - rx, motion[2] - rz);
        // Vanilla ignores the height here, and forgives creative players.
        let wrong = dx.mul_add(dx, dz * dz) > WRONG_SQUARED && mode != Some(GameMode::Creative);
        if (wrong && physics.is_free(&blocks, old)) || physics.enters(&blocks, old, new) {
            return Verdict::Refuse("moved into a block");
        }
        Verdict::Accept
    }

    /// Applies a move that no plugin cancelled, if the blocks allow it. A
    /// refused one sets the client back.
    pub(crate) fn checked_move(
        &mut self,
        player: EntityId,
        m: &Movement,
    ) -> Result<(), &'static str> {
        match self.check(player, m) {
            Verdict::Accept => {
                self.apply_movement(player, m);
                Ok(())
            }
            Verdict::Hold => Ok(()),
            Verdict::Refuse(why) => {
                self.set_back(player);
                Err(why)
            }
        }
    }

    /// Teleports a client to the last accepted position: the one path of a
    /// cancelled and a refused move.
    pub(crate) fn set_back(&mut self, player: EntityId) {
        if let Some(p) = self.parts.positions.get(&player).copied() {
            let back = ClientOp::Teleport {
                position: p.block(),
                rotation: [p.yaw, p.pitch],
            };
            self.apply_client(player, back);
        }
    }
}
