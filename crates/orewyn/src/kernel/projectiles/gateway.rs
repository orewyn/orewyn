//! An ender pearl through an end gateway: it comes out at the exit with no speed, falls, and
//! takes its thrower there when it lands.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use super::{Shot, Thrown};
use crate::kernel::portals::{Opened, Traveller, exit_position};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The distance between two looks along the path of a pearl.
const STRIDE: f64 = 0.125;

fn centre(pos: Pos) -> [f64; 3] {
    pos.map(|v| f64::from(v) + 0.5)
}

/// Where a shot is on its way through a gateway.
#[derive(Debug, Clone, Copy, Default)]
pub(super) enum Passage {
    #[default]
    Before,
    /// It is held in a gateway that waits for its exit.
    Held,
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
        let (exit, exact) = match shot.gateway {
            Passage::Arriving { exit, exact } => (exit, exact),
            Passage::Held => return true,
            Passage::Before | Passage::After => return false,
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
        match self.open_gateway(world, pos) {
            Opened::Exit(exit, exact) => self.send_pearl(shot, pos, exit, exact),
            Opened::Unlinked if self.wait_at_gateway(world, pos, Traveller::Pearl(id)) => {
                shot.gateway = Passage::Held;
                shot.flight.position = centre(pos);
                shot.flight.velocity = [0.0; 3];
            }
            Opened::Unlinked | Opened::Shut => return false,
        }
        self.keep_shot(id, shot.clone());
        true
    }

    /// Puts a pearl on its way from the gateway at `pos` to its exit.
    fn send_pearl(&mut self, shot: &mut Shot, pos: Pos, exit: Pos, exact: bool) {
        if let Some(owner) = shot.owner {
            self.entered_gateway(owner, pos);
        }
        shot.gateway = Passage::Arriving { exit, exact };
        shot.flight.position = centre(exit);
    }

    /// Who threw the pearl `id`, when that player is here.
    pub(crate) fn pearl_thrower(&self, id: EntityId) -> Option<EntityId> {
        let owner = self.entities.all.get(&id)?.shot.as_ref()?.owner;
        owner.filter(|o| self.members.contains_key(o))
    }

    /// Ends the wait of a held pearl: through the gateway at `pos` when it has an exit now,
    /// and on its way down when none came.
    pub(crate) fn release_pearl(&mut self, id: EntityId, pos: Pos, exit: Option<(Pos, bool)>) {
        let shot = self.entities.all.get(&id).and_then(|e| e.shot.clone());
        let Some(mut shot) = shot.filter(|s| matches!(s.gateway, Passage::Held)) else {
            return;
        };
        match exit {
            Some((exit, exact)) => self.send_pearl(&mut shot, pos, exit, exact),
            None => shot.gateway = Passage::After,
        }
        self.keep_shot(id, shot);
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
