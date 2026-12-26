//! The chunks that plugins can read: a snapshot that the kernel updates when chunks change,
//! so a plugin reads the state of the phase and never waits for a job.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::plugin::contracts::Handle;
use orewyn_shared::world::physics::BlockReader;
use orewyn_shared::world::{BlockRegistry, Chunk, ChunkPos, HeightmapKind};

use super::collide::Published;
use super::{Op, Sender, Worlds};

mod causes;
pub(super) mod sections;

/// The most blocks that one plugin writes in one tick.
const MAX_WRITE: usize = 32_768;

/// The `full` chunks of each world, by world ID.
pub(super) type Snapshot = BTreeMap<String, imbl::OrdMap<ChunkPos, Arc<Chunk>>>;

impl Worlds {
    /// Sets the block states that plugins name their states by.
    pub fn set_block_registry(&self, registry: Arc<BlockRegistry>) {
        if let Ok(mut r) = self.registry.write() {
            *r = Some(registry);
        }
    }

    /// The block states, when the instance has them.
    pub fn block_registry(&self) -> Option<Arc<BlockRegistry>> {
        (**self.registry.read().ok()?).clone()
    }

    /// The ID of a state written `name[property=value,...]`.
    ///
    /// # Errors
    ///
    /// When there is no registry, or no such state.
    pub fn state_id(&self, text: &str) -> Result<u32, String> {
        let r = self.registry.read().map_err(|_| super::lock_err())?;
        let reg = r
            .as_ref()
            .as_ref()
            .ok_or("this instance has no block registry")?;
        let (name, props) = match text.split_once('[') {
            Some((n, p)) => (n, p.strip_suffix(']').ok_or("a state ends with `]`")?),
            None => (text, ""),
        };
        let props: Vec<(&str, &str)> = props
            .split(',')
            .filter(|p| !p.is_empty())
            .map(|p| p.split_once('=').ok_or("a property is `name=value`"))
            .collect::<Result<_, _>>()?;
        reg.state_id(name, &props)
            .ok_or_else(|| format!("no block state `{text}`"))
    }

    /// The state of an ID, written `name[property=value,...]`.
    ///
    /// # Errors
    ///
    /// When there is no registry, or no such ID.
    pub fn state_name(&self, id: u32) -> Result<String, String> {
        let r = self.registry.read().map_err(|_| super::lock_err())?;
        let reg = r
            .as_ref()
            .as_ref()
            .ok_or("this instance has no block registry")?;
        reg.state_string(id)
            .ok_or_else(|| format!("no block state {id}"))
    }

    /// Brings the readable chunks of a world up to date: adds the ones that reached `full` and
    /// drops the ones that left memory.
    pub fn publish_chunks(
        &self,
        world: &str,
        ready: impl IntoIterator<Item = Arc<Chunk>>,
        unloaded: &[ChunkPos],
    ) {
        let ready: Vec<_> = ready.into_iter().collect();
        self.paths_changed(
            world,
            ready.iter().map(|c| c.pos).chain(unloaded.iter().copied()),
        );
        if ready.is_empty() && unloaded.is_empty() {
            return;
        }
        let Ok(mut s) = self.chunks.write() else {
            return;
        };
        let Ok(mut versions) = self.versions.write() else {
            return;
        };
        if !s.contains_key(world) {
            s.insert(world.to_owned(), imbl::OrdMap::new());
        }
        if let Some(chunks) = s.get_mut(world) {
            for c in ready {
                versions.publish(world, chunks.get(&c.pos).map(Arc::as_ref), &c);
                chunks.insert(c.pos, c);
            }
            for pos in unloaded {
                chunks.remove(pos);
                versions.forget(world, *pos);
            }
        }
    }

    /// The chunk that a plugin reads at a chunk position: the loaded one, else the fetched one.
    pub(super) fn with_chunk<T>(
        &self,
        world: &str,
        at: ChunkPos,
        f: impl FnOnce(&Chunk) -> Option<T>,
    ) -> Option<T> {
        let s = self.chunks.read().ok()?;
        if let Some(chunk) = s.get(world).and_then(|w| w.get(&at)) {
            return f(chunk);
        }
        drop(s);
        f(self.fetched.read().ok()?.get(world)?.get(&at)?)
    }

    fn at_block<T>(
        &self,
        world: &str,
        x: i32,
        z: i32,
        f: impl FnOnce(&Chunk) -> Option<T>,
    ) -> Option<T> {
        self.with_chunk(world, ChunkPos::of_block(x, z), f)
    }

    /// The block state at each position, `None` where the chunk is neither loaded nor fetched.
    #[must_use]
    pub fn blocks_at(&self, world: &str, at: &[[i32; 3]]) -> Vec<Option<u32>> {
        let (Ok(chunks), Ok(fetched)) = (self.chunks.read(), self.fetched.read()) else {
            return vec![None; at.len()];
        };
        let loaded = Published::of(&chunks, world);
        let brought = Published::of(&fetched, world);
        at.iter()
            .map(|[x, y, z]| {
                loaded
                    .block(*x, *y, *z)
                    .or_else(|| brought.block(*x, *y, *z))
            })
            .collect()
    }

    /// The biome at each position, `None` where the chunk is neither loaded nor fetched.
    #[must_use]
    pub fn biomes_at(&self, world: &str, at: &[[i32; 3]]) -> Vec<Option<u32>> {
        at.iter()
            .map(|[x, y, z]| self.at_block(world, *x, *z, |c| c.biome(*x, *y, *z)))
            .collect()
    }

    /// The height of each column for a heightmap kind: the y of the first free block above the
    /// top, as a world coordinate. `None` where the chunk or the map is missing.
    #[must_use]
    pub fn heights_at(
        &self,
        world: &str,
        kind: HeightmapKind,
        at: &[[i32; 2]],
    ) -> Vec<Option<i32>> {
        at.iter()
            .map(|[x, z]| {
                self.at_block(world, *x, *z, |c| {
                    let v = c.heightmaps.get(
                        kind,
                        usize::try_from(x & 15).ok()?,
                        usize::try_from(z & 15).ok()?,
                    )?;
                    Some(i32::from(v) + c.dimension.min_y)
                })
            })
            .collect()
    }

    /// Asks to set blocks of a world at the end of the tick.
    ///
    /// # Errors
    ///
    /// A handle that is no world, a state that does not exist, or more blocks than a plugin may
    /// write in one tick.
    pub fn set_blocks(
        &self,
        by: &Sender<'_>,
        world: Handle,
        blocks: Vec<([i32; 3], u32)>,
        updates: bool,
    ) -> Result<(), String> {
        let world = self.known(world)?;
        for (_, state) in &blocks {
            self.state_name(*state)?;
        }
        let mut q = self.queue.lock().map_err(|_| super::lock_err())?;
        let waiting: usize = q
            .ops
            .iter()
            .filter(|(k, _)| k.0 == by.plugin)
            .map(|(_, op)| match op {
                Op::SetBlocks(_, blocks, _) => blocks.len(),
                _ => 0,
            })
            .sum();
        if waiting + blocks.len() > MAX_WRITE {
            return Err(format!(
                "a plugin writes at most {MAX_WRITE} blocks in one tick; {waiting} wait and {} more were asked",
                blocks.len()
            ));
        }
        Self::push_locked(&mut q, by, Op::SetBlocks(world, blocks, updates));
        Ok(())
    }
}
