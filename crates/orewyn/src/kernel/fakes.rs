//! The blocks that one player's client shows and the world does not have
//! ([ADR-0365](../../../docs/adr/ADR-0365-plugins-show-fake-blocks.md)). The kernel keeps them,
//! the edge sends them again with each chunk, and nothing of the world sees them.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{ChunkChange, Fake, FakeBlocks, PlayerCommand};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::BlockView;

use crate::kernel::split::{Part, Split};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{FakeChange, FakeRequest};

/// The most positions that show a fake block to one player, over all plugins.
const MAX_PER_PLAYER: usize = 32_768;

type Pos = [i32; 3];

/// Each plugin's fake at a position, oldest first: the last one shows.
type Layers = Vec<(String, Fake)>;

#[derive(Debug, Default)]
pub(crate) struct Fakes {
    players: BTreeMap<EntityId, BTreeMap<Pos, Layers>>,
    /// The sign editors that plugins have open.
    pub(crate) editors: BTreeMap<EntityId, crate::kernel::virtual_screens::Editor>,
    /// The positions that a client is still to be told of.
    untold: BTreeMap<EntityId, BTreeSet<Pos>>,
}

/// Takes `plugin`'s fake away at `pos`; whether it had one.
fn take(all: &mut BTreeMap<Pos, Layers>, pos: Pos, plugin: &str) -> bool {
    let Some(layers) = all.get_mut(&pos) else {
        return false;
    };
    let before = layers.len();
    layers.retain(|(p, _)| p != plugin);
    before != layers.len()
}

impl Fakes {
    pub(crate) fn apply(&mut self, viewer: EntityId, plugin: &str, change: FakeChange) {
        let all = self.players.entry(viewer).or_default();
        let touched = match change {
            FakeChange::Set(blocks) => {
                let mut touched = BTreeSet::new();
                for (pos, fake) in blocks {
                    if all.len() >= MAX_PER_PLAYER && !all.contains_key(&pos) {
                        continue;
                    }
                    let layers = all.entry(pos).or_default();
                    layers.retain(|(p, _)| p != plugin);
                    layers.push((plugin.to_owned(), fake));
                    touched.insert(pos);
                }
                touched
            }
            FakeChange::Clear(positions) => positions
                .into_iter()
                .filter(|&pos| take(all, pos, plugin))
                .collect(),
            FakeChange::ClearAll => all
                .iter_mut()
                .filter_map(|(&pos, layers)| {
                    let before = layers.len();
                    layers.retain(|(p, _)| p != plugin);
                    (before != layers.len()).then_some(pos)
                })
                .collect(),
        };
        all.retain(|_, layers| !layers.is_empty());
        if all.is_empty() {
            self.players.remove(&viewer);
        }
        if !touched.is_empty() {
            self.untold.entry(viewer).or_default().extend(touched);
        }
    }

    /// What `viewer` has to be told: what shows now at each position that changed.
    fn news(&self, viewer: EntityId) -> FakeBlocks {
        let all = self.players.get(&viewer);
        let mut out = FakeBlocks::default();
        for &pos in self.untold.get(&viewer).into_iter().flatten() {
            match all.and_then(|a| a.get(&pos)).and_then(|l| l.last()) {
                Some((_, fake)) => out.shown.push((pos, fake.clone())),
                None => out.cleared.push(pos),
            }
        }
        out
    }

    /// Forgets a player's fakes without telling the client, which drops them by itself:
    /// it left, or it is in another world.
    pub(crate) fn forget(&mut self, viewer: EntityId) {
        self.players.remove(&viewer);
        self.untold.remove(&viewer);
        self.editors.remove(&viewer);
    }
}

impl State {
    /// Applies a change of fake blocks, unless its plugin was turned off in the
    /// meantime: nothing would take them away again.
    pub(crate) fn apply_fake(&mut self, request: FakeRequest) {
        let FakeRequest {
            plugin,
            viewer,
            change,
        } = request;
        if !self.plugin_runs(&plugin) || !self.clients.contains_key(&viewer) {
            return;
        }
        self.fakes.apply(viewer, &plugin, change);
        self.tell_fakes();
    }

    /// Takes a plugin's fakes away from every player.
    pub(crate) fn drop_fakes(&mut self, plugin: &str) {
        let viewers: Vec<EntityId> = self.fakes.players.keys().copied().collect();
        for viewer in viewers {
            self.fakes.apply(viewer, plugin, FakeChange::ClearAll);
        }
        self.tell_fakes();
    }

    /// Tells each client what changed, in one command, so that none of it is lost
    /// alone. A client whose queue is full is told again in a later tick.
    pub(crate) fn tell_fakes(&mut self) {
        let viewers: Vec<EntityId> = self.fakes.untold.keys().copied().collect();
        for viewer in viewers {
            let mut news = self.fakes.news(viewer);
            news.restored = self.real_blocks(viewer, &news.cleared);
            if self.send_command(viewer, PlayerCommand::FakeBlocks(Box::new(news))) {
                self.fakes.untold.remove(&viewer);
            }
        }
    }

    /// The blocks and block entities of the player's world at `positions`, by chunk. A
    /// chunk that is not loaded is left out: it is sent whole when the player gets there.
    fn real_blocks(&self, viewer: EntityId, positions: &[Pos]) -> Vec<ChunkChange> {
        let Some(chunks) = self.members.get(&viewer).and_then(|w| self.chunks.get(w)) else {
            return Vec::new();
        };
        let mut by_chunk: BTreeMap<ChunkPos, Vec<Pos>> = BTreeMap::new();
        for &[x, y, z] in positions {
            let at = ChunkPos::of_block(x, z);
            by_chunk.entry(at).or_default().push([x, y, z]);
        }
        by_chunk
            .into_iter()
            .filter_map(|(at, positions)| {
                let chunk = chunks.full(at)?;
                let blocks = positions
                    .iter()
                    .filter_map(|&p| Some((p, BlockView::state(chunks, p)?)))
                    .collect();
                Some(ChunkChange {
                    chunk,
                    blocks,
                    entities: positions,
                    sky_light: 0,
                    block_light: 0,
                    biomes: false,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;

impl Split for Fakes {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            players,
            editors,
            untold,
        } = self;
        Self {
            players: players.split(part),
            editors: editors.split(part),
            untold: untold.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            players,
            editors,
            untold,
        } = other;
        self.players.join(players);
        self.editors.join(editors);
        self.untold.join(untold);
    }
}
