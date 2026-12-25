//! The carts between the chunk data and the running world.

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{Chunk, ChunkPos, SavedCart};

use super::{Cart, Carts, chunk_at};
use crate::kernel::chunks::WorldChunks;

impl Cart {
    fn saved(&self) -> SavedCart {
        SavedCart {
            kind: self.kind,
            position: self.position,
            motion: self.velocity,
            rotation: [self.yaw, self.pitch],
            flipped: self.flipped,
            nbt: self.nbt.clone(),
        }
    }
}

impl Carts {
    /// Takes up the carts of a chunk that reached `full`. Once a chunk is tracked, the carts
    /// here are the truth and what its data holds is old.
    fn open(&mut self, pos: ChunkPos, carts: &[SavedCart]) {
        if self.tracks(pos) {
            return;
        }
        self.chunks.entry(pos).or_default();
        for saved in carts {
            // A cart filed under the wrong chunk would hide the carts of the chunk it is in.
            if chunk_at(saved.position) != pos {
                tracing::warn!("a minecart of chunk {pos:?} lies outside it and is dropped");
                continue;
            }
            self.add_saved(saved);
        }
    }

    /// Adds a cart as chunk data holds it.
    pub(crate) fn add_saved(&mut self, saved: &SavedCart) {
        let [yaw, pitch] = saved.rotation;
        self.add(Cart {
            kind: saved.kind,
            velocity: saved.motion,
            yaw,
            pitch,
            flipped: saved.flipped,
            nbt: saved.nbt.clone(),
            ..Cart::at(saved.position)
        });
    }

    /// Every cart as chunk data holds it.
    pub(crate) fn all_saved(&self) -> impl Iterator<Item = SavedCart> {
        self.all.values().map(Cart::saved)
    }

    /// Takes away the carts whose hit box meets `area`, with what they hold. Returns their
    /// chunks, which have a change to save.
    pub(crate) fn discard(&mut self, area: &Aabb) -> Vec<ChunkPos> {
        let body = |c: &Cart| Aabb::of_entity(c.position, 0.98, 0.7);
        self.take_where(|c| body(c).intersects(area))
    }

    /// The same for the carts whose stored NBT `gone` says so of.
    pub(crate) fn discard_if(&mut self, gone: impl Fn(&[u8]) -> bool) -> Vec<ChunkPos> {
        self.take_where(|c| gone(&c.nbt))
    }

    fn take_where(&mut self, gone: impl Fn(&Cart) -> bool) -> Vec<ChunkPos> {
        let met = self.all.iter().filter(|(_, c)| gone(c));
        let gone: Vec<u64> = met.map(|(&id, _)| id).collect();
        gone.iter()
            .filter_map(|&id| Some(chunk_at(self.take(id)?.position)))
            .collect()
    }

    /// Forgets every cart, for a world that goes back to its template. The numbers go on, so
    /// that no new cart takes the identity of an old one.
    pub(crate) fn clear(&mut self) {
        self.all.clear();
        self.chunks.clear();
    }

    /// The carts of the chunk at `pos` and of those around it.
    pub(super) fn around(&self, pos: ChunkPos) -> impl Iterator<Item = u64> {
        (-1..=1)
            .flat_map(move |dx| {
                (-1..=1).map(move |dz| ChunkPos {
                    x: pos.x.saturating_add(dx),
                    z: pos.z.saturating_add(dz),
                })
            })
            .filter_map(|p| self.chunks.get(&p))
            .flatten()
            .copied()
    }

    /// Whether a chunk has or had a cart since it loaded.
    pub(crate) fn tracks(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    /// Writes the carts of a chunk into the copy that is saved.
    pub(crate) fn save(&self, pos: ChunkPos, chunk: &mut Chunk) {
        let Some(ids) = self.chunks.get(&pos) else {
            return;
        };
        let saved = ids.iter().filter_map(|id| self.all.get(id));
        chunk.minecarts = Some(saved.map(Cart::saved).collect());
    }

    /// Drops the carts of a chunk that left memory.
    pub(crate) fn close(&mut self, pos: ChunkPos) {
        for id in self.chunks.remove(&pos).unwrap_or_default() {
            self.all.remove(&id);
        }
    }
}

impl WorldChunks {
    /// Takes up the minecarts of a chunk that reached `full`.
    pub(crate) fn open_carts(&mut self, pos: ChunkPos) {
        if let Some(chunk) = self.full(pos)
            && let Some(carts) = &chunk.minecarts
        {
            self.carts.open(pos, carts);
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
