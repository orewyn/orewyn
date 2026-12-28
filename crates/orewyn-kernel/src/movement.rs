//! Movement validation, as vanilla does it
//! ([ADR-0150](../../../docs/adr/ADR-0150-movement-validation-behind-the-movement-event.md)).
//!
//! A world with a physics provider checks each move: too fast, or into a
//! block. A refused move sets the client back to the last accepted position.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::{GameMode, Movement, Stance};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::game_rules::{ELYTRA_MOVEMENT_CHECK, PLAYER_MOVEMENT_CHECK};
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use crate::kernel::chunks::WorldChunks;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

const WIDTH: f64 = 0.6;
/// The heights of a player: standing, sneaking, and swimming or gliding.
const HEIGHTS: [f64; 3] = [1.8, 1.5, 0.6];
/// Vanilla's eye heights in the same poses.
const EYES: [f64; 3] = [1.62, 1.27, 0.4];
const STEP: f64 = 0.6;
/// The square of the distance in blocks that one move packet may cover, on
/// foot and gliding.
// ponytail: vanilla also allows for the speed of a jump and of levitation, which only an
// absurd amplifier takes over this. Upgrade path: add the expected speed of the effects.
const MAX_SQUARED: (f64, f64) = (100.0, 300.0);
/// The square of the horizontal distance by which the client's position may
/// differ from what the blocks allow.
const WRONG_SQUARED: f64 = 0.0625;

mod budget;

/// The moves of each player since the tick began.
pub(crate) type Moves = BTreeMap<EntityId, budget::TickMoves>;

/// The blocks of the loaded chunks of a world. As in vanilla, a chunk that is
/// not loaded stops nothing, so a client that flies ahead of world generation
/// is not set back
/// ([ADR-0190](../../../docs/adr/ADR-0190-moves-into-unloaded-chunks-count.md)).
pub(crate) struct Loaded<'a>(pub Option<&'a WorldChunks>);

impl BlockReader for Loaded<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.0?.full_entry(ChunkPos::of_block(x, z))?.block(x, y, z)
    }
}

/// The index in `HEIGHTS` and `EYES` of the pose of a player.
fn pose(stance: Stance) -> usize {
    if stance.gliding || stance.swimming {
        2
    } else {
        usize::from(stance.sneaking)
    }
}

/// How high above the feet the eyes of a player are in the pose that they are in.
pub(crate) fn eye_height(stance: Stance) -> f64 {
    EYES.get(pose(stance)).copied().unwrap_or(EYES[0])
}

impl State {
    /// How tall the player is in the pose that they are in.
    pub(crate) fn player_height(&self, player: EntityId) -> f64 {
        let stance = self
            .bodies
            .get(&player)
            .map(|b| b.stance)
            .unwrap_or_default();
        HEIGHTS.get(pose(stance)).copied().unwrap_or(HEIGHTS[0])
    }

    /// The physics of the world that a player is in, if the world checks moves.
    pub(crate) fn physics_of(&self, player: EntityId) -> Option<Arc<dyn Physics>> {
        let world = self.members.get(&player)?;
        self.player_settings.physics.get(world).map(Arc::clone)
    }

    pub(crate) fn loaded(&self, player: EntityId) -> Loaded<'_> {
        Loaded(self.members.get(&player).and_then(|w| self.chunks.get(w)))
    }

    /// Whether the game rules limit how far a player moves.
    fn checks_speed(&mut self, player: EntityId, gliding: bool) -> bool {
        let Some(world) = self.members.get(&player) else {
            return true;
        };
        let rules = self.rules.of(&self.commands.rules, &self.cfg, world);
        rules.bool(if gliding {
            ELYTRA_MOVEMENT_CHECK
        } else {
            PLAYER_MOVEMENT_CHECK
        })
    }

    /// Whether a move leaves the border. A player that is already outside, as after the
    /// border closed in, moves freely, and a spectator passes, as in vanilla.
    pub(crate) fn leaves_border(&mut self, player: EntityId, to: [f64; 3]) -> bool {
        let spectates = self
            .worlds
            .client_of(player)
            .is_some_and(|c| c.mode == GameMode::Spectator);
        let Some(from) = self.activity.positions.get(&player).map(Position::block) else {
            return false;
        };
        let Some(bounds) = self.bounds_of(player) else {
            return false;
        };
        let inside = |at| {
            let body = Aabb::of_entity(at, WIDTH, HEIGHTS[0]);
            bounds.contains_box(body.min[0], body.min[2], body.max[0], body.max[2])
        };
        !spectates && inside(from) && !inside(to)
    }

    fn check(&mut self, player: EntityId, m: &Movement) -> Result<(), &'static str> {
        if m.position.is_some_and(|to| self.leaves_border(player, to)) {
            return Err("crossed the world border");
        }
        let (Some(to), Some(physics), Some(from)) = (
            m.position,
            self.physics_of(player),
            self.activity.positions.get(&player).copied(),
        ) else {
            return Ok(());
        };
        let body = self.bodies.get(&player).copied().unwrap_or_default();
        let limited = self.checks_speed(player, body.stance.gliding);
        let moves = self
            .moves
            .entry(player)
            .or_insert_with(|| budget::TickMoves::new(from));
        moves.count += 1;
        // As vanilla, more than five packets in a tick count as five.
        let allowed = if body.stance.gliding {
            MAX_SQUARED.1
        } else {
            MAX_SQUARED.0
        } * f64::from(moves.count.min(5));
        let squared: f64 = to
            .iter()
            .zip(moves.start.block())
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        if limited && squared > allowed {
            return Err("moved too quickly");
        }
        let mode = self.worlds.client_of(player).map(|c| c.mode);
        if mode == Some(GameMode::Spectator) {
            return Ok(());
        }
        let [fx, fy, fz] = from.block();
        let [x, y, z] = to;
        let motion = [x - fx, y - fy, z - fz];
        // The tallest pose and its step up, so no scan below is larger.
        let tallest = Aabb::of_entity(from.block(), WIDTH, HEIGHTS[0] + STEP);
        if !moves.affords(tallest, motion) {
            return Err("moved too far in one tick");
        }
        let blocks = self.loaded(player);
        // The pose that fits: a player under a low ceiling crouches or crawls.
        let height = HEIGHTS
            .into_iter()
            .skip(pose(body.stance))
            .find(|h| physics.is_free(&blocks, Aabb::of_entity(from.block(), WIDTH, *h)))
            .unwrap_or(HEIGHTS[2]);
        let old = Aabb::of_entity(from.block(), WIDTH, height);
        let new = Aabb::of_entity(to, WIDTH, height);
        let [rx, _, rz] = physics.collide(&blocks, old, motion, STEP, body.on_ground);
        let (dx, dz) = (motion[0] - rx, motion[2] - rz);
        // Vanilla ignores the height here, and forgives creative players.
        let wrong = dx.mul_add(dx, dz * dz) > WRONG_SQUARED && mode != Some(GameMode::Creative);
        if (wrong && physics.is_free(&blocks, old)) || physics.enters(&blocks, old, new) {
            return Err("moved into a block");
        }
        Ok(())
    }

    /// Applies a move that no plugin cancelled, if the blocks allow it. A
    /// refused one sets the client back.
    pub(crate) fn checked_move(
        &mut self,
        player: EntityId,
        m: &Movement,
    ) -> Result<(), &'static str> {
        let verdict = self.check(player, m);
        match verdict {
            Ok(()) => {
                let from = self.activity.positions.get(&player).map(Position::block);
                self.apply_movement(player, m);
                if let Some(from) = from {
                    self.note_floating(player, from, m);
                }
            }
            Err(_) => self.set_back(player),
        }
        verdict
    }

    /// Teleports a client to the last accepted position: the one path of a
    /// cancelled and a refused move.
    pub(crate) fn set_back(&mut self, player: EntityId) {
        if let Some(p) = self.activity.positions.get(&player).copied() {
            let back = ClientOp::Teleport {
                position: p.block(),
                rotation: [p.yaw, p.pitch],
            };
            self.apply_client(player, back);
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

    pub(crate) fn update_swimming(&mut self) {
        let swimming: Vec<(EntityId, bool)> = self
            .bodies
            .iter()
            .filter_map(|(&e, body)| {
                let p = self.activity.positions.get(&e)?;
                Some((e, body.stance.sprinting && self.swims(e, p)))
            })
            .collect();
        for (entity, swims) in swimming {
            self.body(entity).stance.swimming = swims;
        }
    }
}
