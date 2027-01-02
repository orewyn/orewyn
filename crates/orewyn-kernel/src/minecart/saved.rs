//! The carts between the chunk data and the running world.

use orewyn_shared::world::{Chunk, ChunkPos, SavedCart};

use super::{Cart, HEIGHT, WIDTH};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::Gravity;
use crate::kernel::vehicle::{Crew, Vehicle};

impl Vehicle for Cart {
    type Saved = SavedCart;
    const FAMILY: &'static str = "minecart";
    const SIZE: [f64; 2] = [WIDTH, HEIGHT];

    fn position(&self) -> [f64; 3] {
        self.position
    }

    fn crew(&mut self) -> &mut Crew {
        &mut self.crew
    }

    fn carried(&self) -> bool {
        self.crew.carried
    }

    fn nbt(&self) -> &[u8] {
        &self.nbt
    }

    fn nbt_mut(&mut self) -> &mut Vec<u8> {
        &mut self.nbt
    }

    fn saved(&self) -> SavedCart {
        SavedCart {
            kind: self.kind,
            position: self.position.into(),
            motion: self.velocity.into(),
            rotation: [self.yaw, self.pitch].into(),
            flipped: self.flipped,
            nbt: self.nbt.clone(),
            riders: self.crew.saved(),
        }
    }

    fn restored(saved: &SavedCart) -> Self {
        let [yaw, pitch] = <[f32; 2]>::from(saved.rotation);
        Self {
            kind: saved.kind,
            velocity: saved.motion.into(),
            yaw,
            pitch,
            flipped: saved.flipped,
            nbt: saved.nbt.clone(),
            crew: Crew::loaded(&saved.riders),
            gravity: Gravity::stored(&saved.nbt),
            ..Self::at(saved.position.into())
        }
    }

    fn saved_position(saved: &SavedCart) -> [f64; 3] {
        saved.position.into()
    }

    fn list(chunk: &mut Chunk) -> &mut Option<Vec<SavedCart>> {
        &mut chunk.minecarts
    }
}

impl WorldChunks {
    /// Takes up the minecarts of a chunk that reached `full`.
    pub(crate) fn open_carts(&mut self, pos: ChunkPos) {
        if let Some(chunk) = self.full(pos)
            && let Some(carts) = &chunk.minecarts
        {
            self.carts.open(pos, carts);
            if carts.iter().any(|c| !c.riders.is_empty()) {
                self.arrived.boarding.insert(pos);
            }
        }
    }
}

impl WorldChunks {
    /// Whether the block of the state conducts redstone power, which starts a cart on a
    /// powered rail.
    pub(crate) fn conducts(&self, state: u32) -> bool {
        let live = self.providers.blocks.iter().filter_map(|p| p.live());
        live.into_iter().any(|l| l.conducts(state))
    }
}
