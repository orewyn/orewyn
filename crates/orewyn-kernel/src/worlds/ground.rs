//! `host:mobs/ground`: the blocks and paths that the minds of a plugin's mobs ask for while
//! they choose. It answers from the published chunks, at once.

use std::cell::RefCell;

use orewyn_shared::world::paths::PathQuery;
use orewyn_shared::world::{BlockPos, db};

use orewyn_shared::world::physics::BlockReader as _;

use super::collide::Published;
use super::{Worlds, lock_err};
use crate::kernel::path::{PathType, Scratch, query};
use orewyn_contracts::contracts::Handle;

/// The bits of [`Worlds::ground_block`], as the contract names them.
const SOLID: u8 = 1;
const WATER: u8 = 1 << 1;
const DOOR: u8 = 1 << 2;
const FOOD: u8 = 1 << 3;

thread_local! {
    /// The buffers of the path searches of this thread.
    static SCRATCH: RefCell<Scratch> = RefCell::default();
    /// The world of the last block question of this thread: a mind asks for blocks of every
    /// mob in every tick, so its ID is written over the last one instead of copied.
    static ASKED: RefCell<String> = RefCell::default();
}

impl Worlds {
    /// The bytes of the path for the bytes of a `PathQuery`; none when there is no path.
    ///
    /// # Errors
    ///
    /// A handle of no world, or a query that no mob has.
    pub fn ground_path(&self, world: Handle, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let world = self.known(world)?;
        let wanted: PathQuery = db::decode(bytes).ok_or("the query is not valid")?;
        query::request(&wanted)?;
        let physics = self.physics.read().map_err(|_| lock_err())?.of(&world);
        let found = self.with_path_world(&world, physics.as_deref(), |blocks| {
            SCRATCH.with_borrow_mut(|scratch| query::search(blocks, &wanted, scratch).0)
        });
        Ok(found
            .flatten()
            .map(|path| db::encode(&path))
            .unwrap_or_default())
    }

    /// What the block at `pos` is, as the bits of `host:mobs/ground`.
    ///
    /// # Errors
    ///
    /// A handle of no world.
    pub fn ground_block(&self, world: Handle, [x, y, z]: [i32; 3]) -> Result<u8, String> {
        ASKED.with_borrow_mut(|id| {
            self.known_into(world, id)?;
            let pos = BlockPos { x, y, z };
            let block = self
                .with_path_world(id, None, |blocks| blocks.block(pos))
                .ok_or("this instance has no path data: run `cargo xtask extract-data`")?;
            let door = block.kind == PathType::DoorWoodClosed;
            let bits = [(block.solid, SOLID), (block.water, WATER), (door, DOOR)];
            let mut all = bits.iter().filter(|(on, _)| *on).fold(0, |a, (_, b)| a | b);
            if self.grazeable(id, [x, y, z]) {
                all |= FOOD;
            }
            Ok(all)
        })
    }

    /// Whether a mob with its feet in the block finds grass to eat.
    fn grazeable(&self, world: &str, [x, y, z]: [i32; 3]) -> bool {
        let Ok(registry) = self.registry_or_err() else {
            return false;
        };
        let name = |y| {
            let chunks = self.chunks.read().ok()?;
            let state = Published::of(&chunks, world).block(x, y, z)?;
            registry.block_name(state)
        };
        let edible = |block| {
            self.facts().is_some_and(|f| {
                f.tagged("block", "minecraft:edible_for_sheep", block)
                    .unwrap_or_default()
            })
        };
        name(y).is_some_and(edible) || name(y - 1) == Some("minecraft:grass_block")
    }
}
