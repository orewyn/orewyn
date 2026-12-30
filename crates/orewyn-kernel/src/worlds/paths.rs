//! The queries of `host:paths` between the plugin that asks and the kernel that
//! searches ([ADR-0272](../../../../docs/adr/ADR-0272-plugins-ask-for-paths.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::paths::{BUSY, MAX_WAITING_PATHS, PathQuery};
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};
use orewyn_shared::world::{BlockPos, ChunkPos, Dimension, db};

use super::collide::Published;
use super::{Sender, Worlds, lock_err};
use crate::kernel::path::{PathBlock, PathRequest, PathStates, PathWorld, query};
use orewyn_contracts::contracts::Handle;

/// The largest list of queries of one call, in bytes.
const MAX_BYTES: usize = 1 << 20;

/// The queries of one call.
#[derive(Debug)]
pub(crate) struct Batch {
    pub plugin: String,
    /// The world to search.
    pub world: String,
    pub ticket: u64,
    /// Each query's number and request.
    pub requests: Vec<(u32, PathRequest)>,
}

#[derive(Debug, Default)]
pub(super) struct PathBooks {
    states: Option<Arc<PathStates>>,
    batches: Vec<Batch>,
    /// How many queries of each plugin have no answer yet.
    waiting: BTreeMap<String, usize>,
    /// The chunks whose blocks changed since the last search, by world.
    changed: BTreeMap<String, BTreeSet<ChunkPos>>,
}

/// The published chunks of one world, as pathfinding sees them.
struct Ground<'a> {
    chunks: &'a super::blocks::Snapshot,
    world: &'a str,
    states: &'a PathStates,
    physics: Option<&'a dyn Physics>,
    height: Dimension,
}

impl<'a> Ground<'a> {
    fn of(
        chunks: &'a super::blocks::Snapshot,
        world: &'a str,
        states: &'a PathStates,
        physics: Option<&'a dyn Physics>,
    ) -> Self {
        // `values().next()` would allocate the iterator, at every block question of a mind.
        let first = chunks.get(world).and_then(|w| w.get_min());
        Self {
            chunks,
            world,
            states,
            physics,
            height: first.map_or(Dimension::OVERWORLD, |(_, c)| c.dimension),
        }
    }
}

impl PathWorld for Ground<'_> {
    fn min_y(&self) -> i32 {
        self.height.min_y
    }

    fn max_y(&self) -> i32 {
        self.height.min_y + self.height.height - 1
    }

    fn block(&self, pos: BlockPos) -> PathBlock {
        Published::of(self.chunks, self.world)
            .block(pos.x, pos.y, pos.z)
            .map_or(PathBlock::AIR, |state| self.states.block(state))
    }

    fn collides(&self, min: [f64; 3], max: [f64; 3]) -> bool {
        // A world without physics loads no chunks: there is nothing to collide with.
        self.physics.is_some_and(|physics| {
            let blocks = Published::of(self.chunks, self.world);
            !physics.is_free(
                &blocks,
                Aabb {
                    min: min.into(),
                    max: max.into(),
                },
            )
        })
    }
}

impl Worlds {
    /// Sets what pathfinding sees in each block state.
    pub fn set_path_states(&self, states: Arc<PathStates>) {
        if let Ok(mut books) = self.paths.lock() {
            books.states = Some(states);
        }
    }

    /// Takes the queries of one call: all of them or none.
    ///
    /// # Errors
    ///
    /// No path data, a query that no mob has, or more waiting queries of the plugin
    /// than [`MAX_WAITING_PATHS`], which says [`BUSY`].
    pub fn ask_paths(&self, by: &Sender<'_>, world: Handle, bytes: &[u8]) -> Result<u64, String> {
        let world = self.known(world)?;
        if bytes.len() > MAX_BYTES {
            return Err(format!(
                "the queries of one call are at most {MAX_BYTES} bytes"
            ));
        }
        let queries: Vec<PathQuery> = db::decode(bytes).ok_or("the queries are not valid")?;
        let requests = queries
            .iter()
            .map(|q| Ok((q.id, query::request(q)?)))
            .collect::<Result<Vec<_>, String>>()?;
        if requests.is_empty() {
            return Err("a call asks for at least one path".to_owned());
        }
        let mut books = self.paths.lock().map_err(|_| lock_err())?;
        if books.states.is_none() {
            return Err(
                "this instance has no path data: run `cargo xtask extract-data`".to_owned(),
            );
        }
        let waiting = books.waiting.get(by.plugin).copied().unwrap_or_default();
        if waiting + requests.len() > MAX_WAITING_PATHS {
            return Err(format!(
                "{BUSY}: {waiting} paths of the plugin wait, and at most {MAX_WAITING_PATHS} may"
            ));
        }
        let ticket = self.reply_ticket(by)?;
        *books.waiting.entry(by.plugin.to_owned()).or_default() += requests.len();
        books.batches.push(Batch {
            plugin: by.plugin.to_owned(),
            world,
            ticket,
            requests,
        });
        Ok(ticket)
    }

    /// The batches of this tick in the order of their senders, so that it does not
    /// depend on which thread ran first, and the chunks that changed.
    pub(crate) fn take_path_work(&self) -> (Vec<Batch>, BTreeMap<String, BTreeSet<ChunkPos>>) {
        let Ok(mut books) = self.paths.lock() else {
            return Default::default();
        };
        let mut batches = std::mem::take(&mut books.batches);
        batches.sort_by(|a, b| (&a.plugin, a.ticket).cmp(&(&b.plugin, b.ticket)));
        (batches, std::mem::take(&mut books.changed))
    }

    /// One query of a plugin has its answer.
    pub(crate) fn path_answered(&self, plugin: &str) {
        if let Ok(mut books) = self.paths.lock()
            && let Some(waiting) = books.waiting.get_mut(plugin)
        {
            *waiting = waiting.saturating_sub(1);
        }
    }

    /// Blocks of these chunks may have changed, so cached paths over them are old.
    pub(super) fn paths_changed(&self, world: &str, chunks: impl IntoIterator<Item = ChunkPos>) {
        if let Ok(mut books) = self.paths.lock() {
            books
                .changed
                .entry(world.to_owned())
                .or_default()
                .extend(chunks);
        }
    }

    /// Runs `search` over a world's published chunks, with the shapes of `physics`.
    pub(crate) fn with_path_world<T>(
        &self,
        world: &str,
        physics: Option<&dyn Physics>,
        search: impl FnOnce(&dyn PathWorld) -> T,
    ) -> Option<T> {
        // No list of one world: a plugin's mind asks for a block of every mob in every tick.
        let states = self.paths.lock().ok()?.states.clone()?;
        let chunks = self.chunks.read().ok()?;
        Some(search(&Ground::of(&chunks, world, &states, physics)))
    }

    /// As [`Worlds::with_path_world`] over several worlds at once, in the order given. The
    /// chunks are locked once, so that the worlds are searched side by side.
    pub(crate) fn with_path_worlds<T>(
        &self,
        worlds: &[(&str, Option<&dyn Physics>)],
        search: impl FnOnce(&[&dyn PathWorld]) -> T,
    ) -> Option<T> {
        let states = self.paths.lock().ok()?.states.clone()?;
        let chunks = self.chunks.read().ok()?;
        let grounds: Vec<Ground<'_>> = worlds
            .iter()
            .map(|&(world, physics)| Ground::of(&chunks, world, &states, physics))
            .collect();
        let grounds: Vec<&dyn PathWorld> =
            grounds.iter().map(|g| -> &dyn PathWorld { g }).collect();
        Some(search(&grounds))
    }
}
