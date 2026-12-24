//! The hoppers and jukeboxes of a running instance, which tick while a player keeps them
//! active.

use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use super::Running;
use crate::kernel::inventory::container::Kind;
use crate::kernel::inventory::transfer::Store;
use crate::kernel::inventory::transfer::hopper;
use crate::kernel::inventory::transfer::jukebox::{self, Playing};
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

impl State {
    /// Takes up a jukebox that was saved while it played.
    pub(super) fn wake_jukebox(&mut self, world: &str, pos: Pos) {
        let data = self.read_container(world, pos);
        let song = jukebox::song_of(&data);
        let Some((song, ticks)) = song.zip(data.song_ticks) else {
            return;
        };
        if let Some(chunks) = self.chunks.get_mut(world) {
            let playing = Playing { song, ticks };
            chunks.live.jukeboxes.entry(pos).or_insert(playing);
        }
    }

    /// Puts `disc` into the jukebox at `pos` and starts its song, or takes the disc out and
    /// stops the song.
    pub(crate) fn set_disc(&mut self, world: &str, pos: Pos, disc: Option<ItemStack>) {
        let mut data = self.read_container(world, pos);
        data.items = disc.map(|stack| (0, stack)).into_iter().collect();
        let items = Arc::clone(&self.inventories.data);
        let mut store = Running {
            state: self,
            world,
            items,
        };
        store.write_block(pos, Kind::Jukebox, &data);
    }

    fn playing_jukeboxes(&self) -> Vec<(String, Pos)> {
        let chunks = self.chunks.iter();
        chunks
            .flat_map(|(name, c)| c.live.jukeboxes.keys().map(|&pos| (name.clone(), pos)))
            .collect()
    }

    /// One tick of the jukeboxes in loaded chunks.
    fn tick_jukeboxes(&mut self, playing: Vec<(String, Pos)>) {
        for (world, pos) in playing {
            let [x, _, z] = pos;
            let loaded = self
                .chunks
                .get(&world)
                .is_some_and(|c| c.full(ChunkPos::of_block(x, z)).is_some());
            if !loaded || !self.parts.in_footprint(&world, x, z) {
                continue;
            }
            let items = Arc::clone(&self.inventories.data);
            let mut store = Running {
                state: self,
                world: &world,
                items,
            };
            jukebox::advance(&mut store, pos);
        }
    }

    /// Ticks the hopper carts and hoppers that a player keeps active.
    pub(crate) fn tick_hoppers(&mut self) {
        // Entities tick before block entities.
        self.tick_hopper_carts();
        // Vanilla ticks a jukebox only while it holds a disc, so it ticks after the hoppers
        // that were there before it, and not in the tick that its disc goes in.
        let playing = self.playing_jukeboxes();
        let worlds: Vec<(String, Vec<Pos>)> = self
            .chunks
            .iter()
            .map(|(name, c)| (name.clone(), c.live.hoppers.in_order()))
            .filter(|(_, hoppers)| !hoppers.is_empty())
            .collect();
        for (world, hoppers) in worlds {
            for pos in hoppers {
                let [x, _, z] = pos;
                let loaded = self
                    .chunks
                    .get(&world)
                    .is_some_and(|c| c.full(ChunkPos::of_block(x, z)).is_some());
                if !loaded || !self.parts.in_footprint(&world, x, z) {
                    continue;
                }
                let items = Arc::clone(&self.inventories.data);
                let mut store = Running {
                    state: self,
                    world: &world,
                    items,
                };
                hopper::tick(&mut store, pos);
            }
        }
        self.tick_jukeboxes(playing);
    }
}
