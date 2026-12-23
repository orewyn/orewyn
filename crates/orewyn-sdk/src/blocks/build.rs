//! Large builds: blocks and block entities over as many ticks as they take, with shapes, block
//! text and schematics of [`satchel`](crate::satchel).

use alloc::collections::VecDeque;
use alloc::format;
use alloc::vec::Vec;

use satchel::geom::BlockPos;
use satchel::schematic::Schematic;

use super::calls::block_bytes;
use super::{BlockEntity, BlockState};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::blocks::write;

/// The blocks of one tick: half of what the host takes, so that the plugin's own writes fit.
const BLOCKS_A_TICK: usize = 16_384;
/// The bytes of block entities of one tick, half of what the host takes.
const BYTES_A_TICK: usize = 2 << 20;
/// How many ticks in a row may refuse a build before it is dropped.
const REFUSALS: u8 = 100;

/// A build that still has something to write.
// ponytail: a reload or a trap forgets the builds that wait. Upgrade path: save them with the
// plugin's state.
#[derive(Debug)]
pub(crate) struct Job {
    world: WorldHandle,
    blocks: Vec<([i32; 3], BlockState)>,
    /// How many of `blocks` are written.
    done: usize,
    entities: VecDeque<BlockEntity>,
    updates: bool,
    refused: u8,
}

/// Block entities as the host takes them.
fn entity_bytes<'a>(entities: impl Iterator<Item = &'a BlockEntity>) -> Vec<u8> {
    let mut out = Vec::new();
    for e in entities {
        out.extend(e.at.iter().flat_map(|v| v.to_le_bytes()));
        out.extend(u32::try_from(e.nbt.len()).unwrap_or(u32::MAX).to_le_bytes());
        out.extend(&e.nbt);
    }
    out
}

/// The NBT of a schematic's block entity with its type as `id`, which `host:blocks` names it
/// by. `data` is network NBT: the compound tag, its entries and the end tag.
fn with_id(id: &str, data: &[u8]) -> Vec<u8> {
    let Some((tag @ 10, entries)) = data.split_first() else {
        return data.to_vec();
    };
    let mut out = Vec::with_capacity(data.len() + id.len() + 7);
    out.extend([*tag, 8, 0, 2, b'i', b'd']);
    out.extend(u16::try_from(id.len()).unwrap_or(0).to_be_bytes());
    out.extend(id.as_bytes());
    out.extend(entries);
    out
}

impl Job {
    /// Writes the next part. Entities follow the last blocks, so their blocks are there.
    fn step(&mut self) -> Result<(), Error> {
        let end = self.blocks.len().min(self.done + BLOCKS_A_TICK);
        let part = self.blocks.get(self.done..end).unwrap_or_default();
        if !part.is_empty() {
            write::set(self.world.to_wit(), &block_bytes(part), self.updates)?;
            self.done = end;
        }
        if self.done < self.blocks.len() {
            return Ok(());
        }
        let mut bytes = 0;
        let count = self
            .entities
            .iter()
            .take_while(|e| {
                bytes += e.nbt.len();
                bytes <= BYTES_A_TICK
            })
            .count()
            .max(1)
            .min(self.entities.len());
        if count > 0 {
            let part = entity_bytes(self.entities.iter().take(count));
            write::set_block_entities(self.world.to_wit(), &part)?;
            self.entities.drain(..count);
        }
        Ok(())
    }

    fn is_done(&self) -> bool {
        self.done >= self.blocks.len() && self.entities.is_empty()
    }

    fn left(&self) -> usize {
        self.blocks.len() - self.done + self.entities.len()
    }
}

impl Ctx {
    /// Sets blocks and then block entities, however many there are: the first 16384 blocks at
    /// the end of this tick, the rest in the ticks after it, in the order given. Builds queue
    /// behind each other. A reload forgets what still waits. Needs `host:blocks/write`.
    ///
    /// # Errors
    ///
    /// When nothing else waits and the host refuses the first part: a stale world handle, a
    /// state that does not exist, a block entity without `id`, the limit of this tick used up
    /// or a missing permission. Nothing is queued then. A part that is refused later is tried
    /// again, and after 100 ticks the build is dropped with a warning.
    pub fn build(
        &mut self,
        world: WorldHandle,
        blocks: Vec<([i32; 3], BlockState)>,
        block_entities: Vec<BlockEntity>,
        updates: bool,
    ) -> Result<(), Error> {
        let mut job = Job {
            world,
            blocks,
            done: 0,
            entities: block_entities.into(),
            updates,
            refused: 0,
        };
        if self.builds.is_empty() {
            job.step()?;
        }
        if !job.is_done() {
            self.builds.push_back(job);
            self.advance_builds = Some(Self::advance_builds);
            write::wake()?;
        }
        Ok(())
    }

    /// Sets one state at every position of a shape or of block text, such as
    /// [`satchel::shapes`](crate::satchel::shapes), over as many ticks as it takes, as
    /// [`Ctx::build`] does.
    ///
    /// # Errors
    ///
    /// As [`Ctx::build`].
    pub fn fill(
        &mut self,
        world: WorldHandle,
        positions: &[BlockPos],
        state: BlockState,
        updates: bool,
    ) -> Result<(), Error> {
        let blocks = positions.iter().map(|p| ([p.x, p.y, p.z], state)).collect();
        self.build(world, blocks, Vec::new(), updates)
    }

    /// Places a schematic, air included, with its block entities, over as many ticks as it
    /// takes. Its lowest corner lands at `at` plus its offset. Neighbours do not react, so the
    /// blocks stay as saved. Needs `host:blocks/read` too, for the states by name.
    ///
    /// # Errors
    ///
    /// When the schematic names a block state that does not exist, and as [`Ctx::build`].
    pub fn paste(
        &mut self,
        world: WorldHandle,
        schematic: &Schematic,
        [x, y, z]: [i32; 3],
    ) -> Result<(), Error> {
        let states: Vec<BlockState> = schematic
            .palette
            .iter()
            .map(|name| self.block_state(name))
            .collect::<Result<_, _>>()?;
        let [ox, oy, oz] = schematic.offset;
        let low = [x + ox, y + oy, z + oz];
        let shift = |p: [i32; 3]| [0, 1, 2].map(|i| low[i].saturating_add(p[i]));
        let blocks = schematic
            .blocks()
            .zip(&schematic.indices)
            .filter_map(|((p, _), i)| {
                let state = states.get(usize::try_from(*i).ok()?)?;
                Some((shift([p.x, p.y, p.z]), *state))
            })
            .collect();
        let entities = schematic
            .block_entities
            .iter()
            .map(|e| BlockEntity {
                at: shift(e.pos),
                nbt: with_id(&e.id, &e.data),
            })
            .collect();
        self.build(world, blocks, entities, false)
    }

    /// The blocks and block entities of builds that still wait to be written.
    #[must_use]
    pub fn building(&self) -> usize {
        self.builds.iter().map(Job::left).sum()
    }

    /// Sets block entities of loaded chunks at the end of the tick, after the blocks set
    /// before them. Each NBT compound names its type in `id`, as
    /// [`Ctx::block_entities`] answers them. At most 4 MiB per plugin and tick.
    ///
    /// # Errors
    ///
    /// When the world handle is stale, a compound is bad, the limit is passed or the
    /// permission is missing.
    pub fn set_block_entities(
        &mut self,
        world: WorldHandle,
        block_entities: &[BlockEntity],
    ) -> Result<(), Error> {
        let bytes = entity_bytes(block_entities.iter());
        Ok(write::set_block_entities(world.to_wit(), &bytes)?)
    }

    /// Writes the next part of the oldest build, when the host wakes the copy.
    fn advance_builds(&mut self) {
        let Some(mut job) = self.builds.pop_front() else {
            return;
        };
        let keep = match job.step() {
            Ok(()) => {
                job.refused = 0;
                !job.is_done()
            }
            Err(why) => {
                job.refused += 1;
                let keep = job.refused < REFUSALS;
                if !keep {
                    self.warn(format!("a build was dropped, {} left: {why}", job.left()));
                }
                keep
            }
        };
        if keep {
            self.builds.push_front(job);
        }
        if !self.builds.is_empty()
            && let Err(why) = write::wake()
        {
            self.warn(format!("a build stalls: {why}"));
        }
    }
}
