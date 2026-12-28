//! The hoppers and jukeboxes of a running instance, which tick while a player keeps them
//! active.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::Reaction;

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
        let mut store = self.running(world);
        store.write_block(pos, Kind::Jukebox, &data);
    }

    /// Applies what a block of `world` did, as for the items that move there.
    pub(crate) fn react_in(&mut self, world: &str, reaction: Reaction) {
        self.running(world).react(reaction);
    }

    /// Starts or stops the song of the jukebox at `pos`, whose disc was just written.
    pub(crate) fn play_disc(&mut self, world: &str, pos: Pos) {
        // What wrote the disc may have broken or replaced the jukebox since.
        if !matches!(self.container_at(world, pos), Some((Kind::Jukebox, _))) {
            return;
        }
        let data = self.read_container(world, pos);
        jukebox::written(&mut self.running(world), pos, &data);
    }

    fn playing_jukeboxes(&self) -> Vec<(String, Pos)> {
        let chunks = self.chunks.iter();
        chunks
            .flat_map(|(name, c)| c.live.jukeboxes.keys().map(|&pos| (name.clone(), pos)))
            .collect()
    }

    /// The store of the block at `pos`, if its chunk is loaded and a player keeps it active.
    fn active<'a>(&'a mut self, world: &'a str, pos: Pos) -> Option<Running<'a>> {
        let [x, _, z] = pos;
        let chunks = self.chunks.get(world)?;
        chunks.full(ChunkPos::of_block(x, z))?;
        if !self.activity.in_footprint(world, x, z) {
            return None;
        }
        Some(self.running(world))
    }

    /// One tick of the jukeboxes in loaded chunks.
    fn tick_jukeboxes(&mut self, playing: Vec<(String, Pos)>) {
        for (world, pos) in playing {
            if let Some(mut store) = self.active(&world, pos) {
                jukebox::advance(&mut store, pos);
            }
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
                if self.claims_tick(&world, pos) {
                    continue;
                }
                if let Some(mut store) = self.active(&world, pos) {
                    hopper::tick(&mut store, pos);
                }
            }
        }
        self.tick_jukeboxes(playing);
    }
}
