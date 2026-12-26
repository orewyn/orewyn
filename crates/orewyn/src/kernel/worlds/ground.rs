//! `host:mobs/ground`: the blocks and paths that the minds of a plugin's mobs ask for while
//! they choose. It answers from the published chunks, at once.

use std::cell::RefCell;

use orewyn_shared::world::paths::PathQuery;
use orewyn_shared::world::{BlockPos, db};

use orewyn_shared::world::physics::BlockReader as _;

use super::collide::Published;
use super::{Worlds, lock_err};
use crate::kernel::path::{PathType, Scratch, query};
use crate::plugin::contracts::Handle;

/// The bits of [`Worlds::ground_block`], as the contract names them.
const SOLID: u8 = 1;
const WATER: u8 = 1 << 1;
const DOOR: u8 = 1 << 2;
const FOOD: u8 = 1 << 3;

thread_local! {
    /// The buffers of the path searches of this thread.
    static SCRATCH: RefCell<Scratch> = RefCell::default();
}

impl Worlds {
    /// The bytes of the path for the bytes of a `PathQuery`; none when there is no path.
    ///
    /// # Errors
    ///
    /// A handle of no world, or a query that no mob has.
    pub(crate) fn ground_path(&self, world: Handle, bytes: &[u8]) -> Result<Vec<u8>, String> {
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
    pub(crate) fn ground_block(&self, world: Handle, [x, y, z]: [i32; 3]) -> Result<u8, String> {
        let world = self.known(world)?;
        let pos = BlockPos { x, y, z };
        let block = self
            .with_path_world(&world, None, |blocks| blocks.block(pos))
            .ok_or("this instance has no path data: run `cargo xtask extract-data`")?;
        let door = block.kind == PathType::DoorWoodClosed;
        let bits = [(block.solid, SOLID), (block.water, WATER), (door, DOOR)];
        let mut all = bits.iter().filter(|(on, _)| *on).fold(0, |a, (_, b)| a | b);
        if self.grazeable(&world, [x, y, z]) {
            all |= FOOD;
        }
        Ok(all)
    }

    /// Whether a mob with its feet in the block finds grass to eat.
    fn grazeable(&self, world: &str, [x, y, z]: [i32; 3]) -> bool {
        let name = |y| {
            let chunks = self.chunks.read().ok()?;
            let state = Published::of(&chunks, world).block(x, y, z)?;
            self.state_name(state).ok()
        };
        // A state name may end in its properties.
        let id = |n: &str| n.split('[').next().unwrap_or_default().to_owned();
        let edible = |n: String| {
            self.facts().is_some_and(|f| {
                f.tagged("block", "minecraft:edible_for_sheep", &id(&n))
                    .unwrap_or_default()
            })
        };
        name(y).is_some_and(edible)
            || name(y - 1).is_some_and(|n| id(&n) == "minecraft:grass_block")
    }
}
