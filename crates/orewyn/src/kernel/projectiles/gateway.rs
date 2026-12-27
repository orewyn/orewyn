//! An ender pearl through an end gateway: it comes out at the exit with no speed, falls, and
//! takes its thrower there when it lands.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use super::{Shot, Thrown};
use crate::kernel::portals::exit_position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The distance between two looks along the path of a pearl.
const STRIDE: f64 = 0.125;

/// Where a shot is on its way through a gateway.
#[derive(Debug, Clone, Copy, Default)]
pub(super) enum Passage {
    #[default]
    Before,
    /// It is at the exit, whose chunks are loading.
    Arriving { exit: Pos, exact: bool },
    /// It went through one, and goes through no other.
    After,
}

impl State {
    /// Sets an arriving pearl down once the chunks around its exit are loaded; whether the
    /// shot was arriving, and so has had its tick.
    pub(super) fn arrive_shot(&mut self, id: EntityId) -> bool {
        let Some(entity) = self.entities.all.get(&id) else {
            return false;
        };
        let Some(mut shot) = entity.shot.clone() else {
            return false;
        };
        let Passage::Arriving { exit, exact } = shot.gateway else {
            return false;
        };
        let world = entity.world();
        let at = ChunkPos::of_block(exit[0], exit[2]);
        if let Some(chunks) = self.chunks.get(world).filter(|c| c.all_full(at, 1)) {
            shot.flight.position = exit_position(chunks, exit, exact);
            shot.flight.velocity = [0.0; 3];
            shot.gateway = Passage::After;
        }
        self.keep_shot(id, shot);
        true
    }

    /// Takes a pearl that flew from `before` into an open gateway to its exit.
    pub(super) fn through_gateway(
        &mut self,
        id: EntityId,
        world: &str,
        shot: &mut Box<Shot>,
        before: [f64; 3],
    ) -> bool {
        if shot.kind != Thrown::EnderPearl || !matches!(shot.gateway, Passage::Before) {
            return false;
        }
        let Some(pos) = self.gateway_on_path(world, before, shot.flight.position) else {
            return false;
        };
        let Some((exit, exact)) = self.open_gateway(world, pos) else {
            return false;
        };
        if let Some(owner) = shot.owner {
            self.entered_gateway(owner, pos);
        }
        shot.gateway = Passage::Arriving { exit, exact };
        shot.flight.position = [0, 1, 2].map(|i| f64::from(exit[i]) + 0.5);
        self.keep_shot(id, shot.clone());
        true
    }

    fn gateway_on_path(&self, world: &str, from: [f64; 3], to: [f64; 3]) -> Option<Pos> {
        let chunks = self.chunks.get(world)?;
        let length = [0, 1, 2]
            .map(|i| (to[i] - from[i]).abs())
            .into_iter()
            .fold(0.0, f64::max);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a shot flies a few blocks a tick"
        )]
        let steps = (length / STRIDE).ceil().clamp(1.0, 256.0) as u32;
        (0..=steps).find_map(|step| {
            let part = f64::from(step) / f64::from(steps);
            #[expect(clippy::cast_possible_truncation, reason = "a block coordinate")]
            let pos = [0, 1, 2].map(|i| (from[i] + (to[i] - from[i]) * part).floor() as i32);
            (chunks.block_name_at(pos) == Some("minecraft:end_gateway")).then_some(pos)
        })
    }
}
