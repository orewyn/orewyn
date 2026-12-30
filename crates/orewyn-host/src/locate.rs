//! The thread that answers the searches of `host:structures` and the `nearest` searches of
//! `host:blocks`. A search can cost tens of milliseconds, so it never runs in a tick
//! ([ADR-0200](../../../docs/adr/ADR-0200-structure-searches-run-beside-the-tick.md)).

use std::sync::mpsc::{Receiver, Sender, channel};

use crate::kernel::{PointSearch, Searchable};
use crate::model::{EdgeLink, HostReply};
use crate::plugin::host::later;
use orewyn_shared::world::BlockPos;
use orewyn_shared::world::codec::{encode_biomes_answer, encode_nearest};
use orewyn_shared::world::provider::Sought;
use orewyn_shared::world::structures::encode_located;

/// What one search looks for.
pub(crate) enum Work {
    Structure {
        world: Searchable,
        structure: String,
        from: [i32; 3],
        radius: i32,
    },
    /// As `/locate structure`, which also takes a tag and says what it found.
    Tagged {
        world: Searchable,
        structure: String,
        from: [i32; 3],
    },
    Biome {
        world: Searchable,
        biome: String,
        from: [i32; 3],
    },
    Point(PointSearch),
    BiomesAt {
        world: Searchable,
        positions: Vec<BlockPos>,
    },
}

/// One search, with the reply that waits for its answer.
pub(crate) struct Search {
    pub(crate) work: Work,
    pub(crate) reply: HostReply,
}

/// The way to the search thread. The default has none.
#[derive(Default)]
pub struct Locator {
    jobs: Option<Sender<Search>>,
}

impl Locator {
    /// Starts the thread; the answers go to the kernel through `link`. The thread ends when
    /// the locator is dropped.
    ///
    /// # Errors
    ///
    /// When the thread cannot start.
    pub fn new(link: EdgeLink) -> std::io::Result<Self> {
        // It needs no bound of its own: each search holds one of the few `Job::Search` slots
        // of its plugin until its answer arrives.
        let (jobs, waiting) = channel();
        crate::kernel::spawn_thread("orewyn-locate", move || run(&waiting, &link))?;
        Ok(Self { jobs: Some(jobs) })
    }

    /// Queues a search. Without a thread, as in a replay, nothing searches.
    pub(crate) fn submit(&self, search: Search) {
        if let Some(jobs) = &self.jobs {
            // The thread ends only after the locator.
            let _ = jobs.send(search);
        }
    }
}

fn run(waiting: &Receiver<Search>, link: &EdgeLink) {
    for Search { work, reply } in waiting {
        let mut reply = Box::new(reply);
        match work {
            Work::Structure {
                world,
                structure,
                from,
                radius,
            } => {
                let found =
                    world
                        .generator
                        .locate_structure(&world.ctx, &structure, from.into(), radius);
                reply.bytes = encode_located(&found);
                later::deliver(reply, |reply| link.located(reply));
            }
            Work::Tagged {
                world,
                structure,
                from,
            } => {
                let sought = Sought::Structure(&structure);
                let found = world.generator.find(&world.ctx, sought, from.into());
                reply.bytes = encode_nearest(&found);
                later::deliver(reply, |reply| link.nearest(reply));
            }
            Work::Biome { world, biome, from } => {
                let found = world
                    .generator
                    .find(&world.ctx, Sought::Biome(&biome), from.into());
                reply.bytes = encode_nearest(&found);
                later::deliver(reply, |reply| link.nearest(reply));
            }
            Work::Point(search) => {
                reply.bytes = encode_nearest(&search());
                later::deliver(reply, |reply| link.nearest(reply));
            }
            Work::BiomesAt { world, positions } => {
                let found = world.generator.biomes(&world.ctx, &positions);
                reply.bytes = encode_biomes_answer(&found);
                later::deliver(reply, |reply| link.biomes(reply));
            }
        }
    }
}
