//! The count of what every owner holds.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;
use uuid::Uuid;

mod chunks;

use super::Holder;
use super::tally::{Held, count};
use crate::kernel::tick::State;
use crate::model::item::{ItemData, ItemStack};

/// What one owner holds, and where it is.
#[derive(Debug)]
pub(super) struct Owner {
    pub world: String,
    pub at: [f64; 3],
    pub items: Held,
}

#[derive(Debug, Default)]
pub(super) struct Census {
    pub owners: BTreeMap<Holder, Owner>,
    /// The chunks that were loaded.
    pub chunks: BTreeSet<(String, ChunkPos)>,
    /// The worlds that load chunks.
    pub worlds: BTreeSet<String>,
    /// The players who were connected.
    pub players: BTreeSet<Uuid>,
    /// The stacks of each block entity, with the bytes that they were read from.
    pub blocks: BTreeMap<(String, Pos), (Vec<u8>, Held)>,
}

impl Census {
    /// Whether `holder`, at `at`, was or is in reach of this count.
    pub(super) fn covers(&self, holder: &Holder, world: &str, at: [f64; 3]) -> bool {
        self.owners.contains_key(holder)
            || match holder {
                Holder::Player(uuid) => self.players.contains(uuid),
                Holder::Entity(_) | Holder::Block(..) => {
                    let chunk = chunk_of(at);
                    // A world without blocks holds its entities everywhere.
                    !self.worlds.contains(world) || self.chunks.contains(&(world.to_owned(), chunk))
                }
            }
    }

    fn add<'a>(
        &mut self,
        items: &ItemData,
        holder: Holder,
        world: &str,
        at: [f64; 3],
        stacks: impl IntoIterator<Item = &'a ItemStack>,
    ) {
        let held = count(items, stacks);
        if !held.is_empty() {
            self.put(holder, world, at, held);
        }
    }

    fn put(&mut self, holder: Holder, world: &str, at: [f64; 3], held: Held) {
        let owner = self.owners.entry(holder).or_insert_with(|| Owner {
            world: world.to_owned(),
            at,
            items: Held::new(),
        });
        for (item, n) in held {
            *owner.items.entry(item).or_default() += n;
        }
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
fn chunk_of([x, _, z]: [f64; 3]) -> ChunkPos {
    ChunkPos::of_block(x.floor() as i32, z.floor() as i32)
}

impl State {
    /// What every owner holds now. `cache` is the block cache of the last count.
    // ponytail: every owner is counted in every tick that a plugin listens. Upgrade path:
    // count only what was written, once items have one way to be written.
    pub(super) fn item_census(&self, cache: BTreeMap<(String, Pos), (Vec<u8>, Held)>) -> Census {
        let mut census = Census::default();
        self.count_players(&mut census);
        self.count_entities(&mut census);
        self.count_chunks(&mut census, cache);
        census
    }

    fn count_players(&self, census: &mut Census) {
        for (&uuid, &player) in &self.players {
            if !self.clients.contains_key(&player) {
                continue;
            }
            census.players.insert(uuid);
            let Some(inventory) = self.inventories.players.get(&player) else {
                continue;
            };
            let world = self.members.get(&player).map_or("", String::as_str);
            let at = self.activity.positions.get(&player);
            let at = at.map_or([0.0; 3], |p| p.block().map(f64::from));
            // The first slot of each grid shows what a craft would make.
            let menu = inventory.menu.as_ref().map(|m| m.held().1);
            let stacks = inventory
                .own
                .iter()
                .skip(1)
                .chain(inventory.table.iter().skip(1))
                .chain(&inventory.ender)
                .flatten()
                .chain(&inventory.cursor)
                .chain(menu.iter().flatten().map(|(_, s)| s));
            census.add(
                &self.inventories.data,
                Holder::Player(uuid),
                world,
                at,
                stacks,
            );
        }
    }

    fn count_entities(&self, census: &mut Census) {
        for entity in self.entities.all.values() {
            let loose = entity.loose.as_ref().and_then(|l| l.item());
            let shot = entity.shot.as_ref().and_then(|s| s.item());
            let gear = entity.gear.iter().flat_map(|g| g.items.iter().flatten());
            let mut stacks = loose.or(shot).into_iter().chain(gear).peekable();
            if stacks.peek().is_some() {
                let holder = Holder::Entity(entity.uuid);
                census.add(
                    &self.inventories.data,
                    holder,
                    entity.world(),
                    entity.position,
                    stacks,
                );
            }
        }
    }
}
