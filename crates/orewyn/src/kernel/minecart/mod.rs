//! Minecarts: the carts of each world, their ride along rails and what players do to them
//! ([ADR i0633](../../../docs/adr/i0633-minecarts.md)). The physics is vanilla's old minecart
//! behaviour; the experimental one is not built.
//!
//! `ponytail:` only the plain minecart, with no riders: the other kinds are #634 and riding is
//! #635. Plugins see no carts; upgrade path: the entity framework with sizes and movement.

mod push;
mod rail;
mod ride;
mod step;
mod use_cart;

pub(crate) use use_cart::ITEM;

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{Chunk, ChunkPos, SavedCart};
use uuid::Uuid;

use crate::kernel::chunks::WorldChunks;
use crate::model::{Metadata, MetadataValue};

/// The width and height of a minecart.
// Vanilla states them as `float`, and the physics sees what that rounds to.
pub(crate) const WIDTH: f64 = 0.98_f32 as f64;
pub(crate) const HEIGHT: f64 = 0.7_f32 as f64;

/// The indexes of the hurt time, hurt direction and damage in the cart's data.
const HURT: u8 = 8;
const HURT_DIR: u8 = 9;
const DAMAGE: u8 = 10;

/// One minecart.
#[derive(Debug, Clone)]
pub(crate) struct Cart {
    pub position: [f64; 3],
    /// Blocks per tick.
    pub velocity: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    /// Whether the yaw is turned around, as the cart rides backwards.
    flipped: bool,
    /// Ticks that the wobble of a hit lasts.
    pub hurt_time: i32,
    pub hurt_dir: i32,
    pub damage: f32,
    /// Whether the last tick changed what the clients show of the wobble.
    pub changed: bool,
    /// What the saved entity had that the kernel does not read.
    nbt: Vec<u8>,
}

impl Cart {
    /// A new cart at rest.
    pub(crate) fn at(position: [f64; 3]) -> Self {
        Self {
            position,
            velocity: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            flipped: false,
            hurt_time: 0,
            hurt_dir: 1,
            damage: 0.0,
            changed: false,
            nbt: Vec::new(),
        }
    }

    /// The values of its synchronised data.
    pub(crate) fn metadata(&self) -> Vec<Metadata> {
        vec![
            (HURT, MetadataValue::Int(self.hurt_time)),
            (HURT_DIR, MetadataValue::Int(self.hurt_dir)),
            (DAMAGE, MetadataValue::Float(self.damage)),
        ]
    }
}

/// The minecarts of one world.
#[derive(Debug, Default)]
pub(crate) struct Carts {
    /// By number, which is the order in which they appeared.
    all: BTreeMap<u64, Cart>,
    /// The numbers by chunk. A chunk stays here when its last cart has left, so that its next
    /// save says so.
    chunks: BTreeMap<ChunkPos, BTreeSet<u64>>,
    next: u64,
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
pub(crate) fn block_of([x, y, z]: [f64; 3]) -> Pos {
    [x.floor() as i32, y.floor() as i32, z.floor() as i32]
}

pub(crate) fn chunk_at(position: [f64; 3]) -> ChunkPos {
    let [x, _, z] = block_of(position);
    ChunkPos::of_block(x, z)
}

impl Carts {
    /// Adds a cart and returns its number.
    pub(crate) fn add(&mut self, cart: Cart) -> u64 {
        let id = self.next;
        self.next += 1;
        self.put(id, cart);
        id
    }

    /// Puts a cart under its number, in the chunk where it is.
    fn put(&mut self, id: u64, cart: Cart) {
        self.chunks
            .entry(chunk_at(cart.position))
            .or_default()
            .insert(id);
        self.all.insert(id, cart);
    }

    /// Takes a cart out.
    pub(crate) fn take(&mut self, id: u64) -> Option<Cart> {
        let cart = self.all.remove(&id)?;
        if let Some(ids) = self.chunks.get_mut(&chunk_at(cart.position)) {
            ids.remove(&id);
        }
        Some(cart)
    }

    /// Every cart with its number.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u64, &Cart)> {
        self.all.iter().map(|(&id, c)| (id, c))
    }

    /// The identity that clients know a cart of `world` by.
    pub(crate) fn uuid(world: &str, id: u64) -> Uuid {
        let hash = crate::model::hash_bytes(format!("minecart:{world}").as_bytes());
        let mut bytes = Uuid::from_u64_pair(hash, id).into_bytes();
        bytes[6] = 0x30 | (bytes[6] & 0x0f);
        bytes[8] = 0x80 | (bytes[8] & 0x3f);
        Uuid::from_bytes(bytes)
    }

    /// Takes up the carts of a chunk that reached `full`. Once a chunk is tracked, the carts
    /// here are the truth and what its data holds is old.
    fn open(&mut self, pos: ChunkPos, carts: &[SavedCart]) {
        if self.tracks(pos) {
            return;
        }
        for saved in carts {
            let [yaw, pitch] = saved.rotation;
            self.add(Cart {
                velocity: saved.motion,
                yaw,
                pitch,
                flipped: saved.flipped,
                nbt: saved.nbt.clone(),
                ..Cart::at(saved.position)
            });
        }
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
        chunk.minecarts = Some(
            saved
                .map(|c| SavedCart {
                    position: c.position,
                    motion: c.velocity,
                    rotation: [c.yaw, c.pitch],
                    flipped: c.flipped,
                    nbt: c.nbt.clone(),
                })
                .collect(),
        );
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
    fn conducts(&self, state: u32) -> bool {
        let live = self.providers.blocks.iter().filter_map(|p| p.live());
        live.into_iter().any(|l| l.conducts(state))
    }
}
