//! What the players of a proxy share. Each chunk and entity update arrives once
//! for each player: keeping one copy lets the edge encode it once, and each
//! stay keeps the chunks that its client has loaded.

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

use orewyn_shared::world::Chunk;

use crate::model::{EntityUpdate, PlayerCommand, Tracked};

/// The entity updates that are kept to be compared with.
const UPDATES: usize = 4096;

/// The chunks that one client has, by position.
pub(super) type Loaded = BTreeMap<(i32, i32), Arc<Chunk>>;

/// The copies that players share.
#[derive(Default)]
pub(super) struct Shared {
    chunks: BTreeMap<(i32, i32), Weak<Chunk>>,
    /// The size of `chunks` at which the dead entries go.
    prune_at: usize,
    updates: BTreeMap<u64, Arc<EntityUpdate>>,
}

impl Shared {
    /// The kept copy of `chunk`, or `chunk` itself, which is kept then.
    fn chunk(&mut self, chunk: &Arc<Chunk>) -> Arc<Chunk> {
        let at = (chunk.pos.x, chunk.pos.z);
        // ponytail: one copy for each position, so worlds that are seen at once share
        // nothing where they overlap. Upgrade path: key by world too.
        if let Some(kept) = self.chunks.get(&at).and_then(Weak::upgrade)
            && kept == *chunk
        {
            return kept;
        }
        self.chunks.insert(at, Arc::downgrade(chunk));
        if self.chunks.len() > self.prune_at {
            self.chunks.retain(|_, kept| kept.strong_count() > 0);
            self.prune_at = self.chunks.len() * 2 + 64;
        }
        Arc::clone(chunk)
    }

    /// The same for an entity update.
    fn update(&mut self, update: &Arc<EntityUpdate>) -> Arc<EntityUpdate> {
        if let Some(kept) = self.updates.get(&update.id)
            && kept == update
        {
            return Arc::clone(kept);
        }
        if self.updates.len() >= UPDATES {
            self.updates.clear();
        }
        self.updates.insert(update.id, Arc::clone(update));
        Arc::clone(update)
    }

    /// Puts the shared copies into `command` and notes what the client will have.
    pub(super) fn keep(&mut self, loaded: &mut Loaded, command: &mut PlayerCommand) {
        match command {
            PlayerCommand::Chunks(chunks) => {
                for chunk in chunks {
                    *chunk = self.chunk(chunk);
                    loaded.insert((chunk.pos.x, chunk.pos.z), Arc::clone(chunk));
                }
            }
            PlayerCommand::ChunkChanged(change) => {
                // ponytail: each player of a proxy has its own copy of the change, so the edge
                // builds its packets for each. Upgrade path: share equal changes, as updates.
                let change = Arc::make_mut(change);
                change.chunk = self.chunk(&change.chunk);
                let at = (change.chunk.pos.x, change.chunk.pos.z);
                if let Some(held) = loaded.get_mut(&at) {
                    *held = Arc::clone(&change.chunk);
                }
            }
            PlayerCommand::Forget(gone) => {
                for at in gone {
                    loaded.remove(at);
                }
            }
            PlayerCommand::Respawn(_) | PlayerCommand::MoveSeamlessly(_) => loaded.clear(),
            PlayerCommand::Others(changes) => {
                for change in changes {
                    if let Tracked::Update(update) = change {
                        *update = self.update(update);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::codec::{decode_chunk, encode_chunk};

    use super::*;

    fn chunk(x: i32) -> Arc<Chunk> {
        let formats = orewyn_shared::world::Formats {
            blocks: orewyn_shared::world::Strategy::Blocks { global_bits: 15 },
            biomes: orewyn_shared::world::Strategy::Biomes { global_bits: 7 },
        };
        let pos = orewyn_shared::world::ChunkPos { x, z: 0 };
        let dimension = orewyn_shared::world::Dimension {
            min_y: 0,
            height: 16,
            sky_light: true,
        };
        Arc::new(Chunk::empty(pos, dimension, formats, 0, 0))
    }

    /// The same chunk as two messages of the link bring it.
    fn read(chunk: &Chunk) -> Arc<Chunk> {
        Arc::new(decode_chunk(&encode_chunk(chunk)).unwrap())
    }

    #[test]
    fn players_share_a_chunk_until_it_changes_or_they_forget_it() {
        let mut shared = Shared::default();
        let (mut first, mut second) = (Loaded::new(), Loaded::new());
        let source = chunk(3);
        for loaded in [&mut first, &mut second] {
            shared.keep(loaded, &mut PlayerCommand::Chunks(vec![read(&source)]));
        }
        assert!(Arc::ptr_eq(&first[&(3, 0)], &second[&(3, 0)]));
        shared.keep(&mut first, &mut PlayerCommand::Forget(vec![(3, 0)]));
        assert!(first.is_empty());
        assert_eq!(Arc::strong_count(&second[&(3, 0)]), 1);
    }
}
