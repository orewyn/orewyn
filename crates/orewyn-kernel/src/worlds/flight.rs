//! The stored values that the kernel has taken from the queue and that no view shows yet
//! ([ADR-0660](../../../../docs/adr/ADR-0660-taken-changes-stay-readable.md)). A plugin
//! reads them over what is published.
//!
//! A view shares the layer of the live worlds until the publication of a tick, which starts
//! a new one. So an older view keeps what it showed once.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use arc_swap::ArcSwap;
use orewyn_shared::world::{BlockPos, ChunkPos, plugin_data};
use uuid::Uuid;

use super::mark::Mark;
use super::{EntityChange, EntityTarget, Op};

/// What holds values.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Owner {
    World(String),
    Chunk(String, ChunkPos, Option<BlockPos>),
    Player(Uuid),
    Entity(EntityTarget),
}

#[derive(Debug, Clone)]
struct Write {
    plugin: String,
    key: String,
    entry: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
struct Values {
    /// A spawn: nothing that is published under this name is its own.
    fresh: bool,
    /// In the order in which the kernel applies them.
    writes: Vec<Write>,
}

impl Values {
    /// What `base` holds after these writes, each checked as the kernel checks it.
    fn over(&self, base: Vec<u8>) -> Vec<u8> {
        let base = if self.fresh { Vec::new() } else { base };
        // ponytail: decodes the values once for each write; apply them to one decoded copy
        // when it shows.
        self.writes.iter().fold(base, |now, w| {
            plugin_data::checked(&now, &w.plugin, &w.key, &w.entry)
                .and_then(|value| plugin_data::with(&now, &w.key, value))
                .unwrap_or(now)
        })
    }
}

type Writes = BTreeMap<Owner, Values>;

#[derive(Debug, Default)]
struct Inner {
    all: Writes,
    /// Those taken after [`Flight::seal`], which the next publication may not show.
    late: Option<Writes>,
}

fn add(to: &mut Writes, op: &Op) {
    let (owner, plugin, key, entry) = match op {
        Op::Data(w) => {
            let owner = Owner::Chunk(w.world.clone(), w.owner.chunk, w.owner.block);
            (owner, &w.plugin, &w.key, &w.entry)
        }
        Op::WorldData(w) => (Owner::World(w.world.clone()), &w.plugin, &w.key, &w.entry),
        Op::PlayerData(w) => (Owner::Player(w.player), &w.plugin, &w.key, &w.entry),
        Op::EntityData(w) => (Owner::Entity(w.target.clone()), &w.plugin, &w.key, &w.entry),
        Op::PluginEntity {
            key,
            change: EntityChange::Spawn { .. },
        } => {
            let fresh = Values {
                fresh: true,
                writes: Vec::new(),
            };
            to.insert(Owner::Entity(EntityTarget::Owned(key.clone())), fresh);
            return;
        }
        _ => return,
    };
    to.entry(owner).or_default().writes.push(Write {
        plugin: plugin.clone(),
        key: key.clone(),
        entry: entry.clone(),
    });
}

/// The taken writes of one layer.
#[derive(Debug, Default)]
pub(super) struct Flight(Mutex<Inner>);

impl Flight {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What `owner` holds, when `base` is what is published of it.
    pub(super) fn over(&self, owner: &Owner, base: Vec<u8>) -> Vec<u8> {
        match self.inner().all.get(owner) {
            Some(values) => values.over(base),
            None => base,
        }
    }

    /// The same for a chunk and all of its blocks.
    pub(super) fn over_chunk(
        &self,
        world: &str,
        at: ChunkPos,
        mut held: BTreeMap<Option<BlockPos>, Vec<u8>>,
    ) -> BTreeMap<Option<BlockPos>, Vec<u8>> {
        let first = Owner::Chunk(world.to_owned(), at, None);
        for (owner, values) in self.inner().all.range(first..) {
            let Owner::Chunk(w, chunk, block) = owner else {
                break;
            };
            if w != world || *chunk != at {
                break;
            }
            let now = held.entry(*block).or_default();
            *now = values.over(std::mem::take(now));
        }
        held
    }
}

/// The layer that the live worlds add to, and in a view the one that it holds.
#[derive(Debug, Default)]
pub(super) struct Layer {
    newest: Arc<ArcSwap<Flight>>,
    held: Option<Arc<Flight>>,
    /// Whether a new layer started since the last publication.
    changed: AtomicBool,
    mark: Mark,
}

impl Layer {
    /// The layer that goes with the tables of these worlds.
    pub(super) fn load(&self) -> Arc<Flight> {
        self.held.clone().unwrap_or_else(|| self.newest())
    }

    /// The layer that goes with what is read live and not from a view, such as the values
    /// of players.
    pub(super) fn newest(&self) -> Arc<Flight> {
        self.newest.load_full()
    }

    /// Adds what the kernel has taken, in the order in which it applies it.
    pub(super) fn take_in<'a>(&self, ops: impl Iterator<Item = &'a Op>) {
        let flight = self.load();
        let mut inner = flight.inner();
        let inner = &mut *inner;
        for op in ops {
            add(&mut inner.all, op);
            if let Some(late) = &mut inner.late {
                add(late, op);
            }
        }
    }

    /// The kernel is about to publish its tables: what is taken from now may miss them.
    pub(super) fn seal(&self) {
        self.load().inner().late = Some(Writes::new());
    }

    /// Starts the layer of the next view, which keeps only what was taken after the seal.
    pub(super) fn turn(&self) {
        let flight = self.load();
        let mut inner = flight.inner();
        let late = inner.late.take();
        if inner.all.is_empty() {
            return;
        }
        let next = Inner {
            all: late.unwrap_or_default(),
            late: None,
        };
        self.newest.store(Arc::new(Flight(Mutex::new(next))));
        self.changed.store(true, Ordering::Release);
        self.mark.set();
    }

    pub(super) fn freeze(&self) -> Self {
        Self {
            newest: Arc::clone(&self.newest),
            held: Some(self.load()),
            changed: AtomicBool::new(false),
            mark: Mark::default(),
        }
    }

    /// [`Layer::freeze`] for a publication, which takes no lock either.
    pub(super) fn publish(&self) -> Self {
        self.changed.store(false, Ordering::Release);
        self.freeze()
    }

    /// Whether a new layer started since the last publication.
    pub(super) fn changed(&self) -> bool {
        self.changed.load(Ordering::Acquire)
    }

    pub(super) fn connect(&mut self, mark: &Mark) {
        self.mark = mark.clone();
    }
}

#[cfg(test)]
mod tests;
