//! The thread that answers the structure searches of `host:structures`. A search can cost
//! tens of milliseconds, so it never runs in a tick
//! ([ADR-0200](../../../docs/adr/ADR-0200-structure-searches-run-beside-the-tick.md)).

use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

use crate::kernel::Searchable;
use crate::model::{EdgeLink, HostReply};
use orewyn_shared::world::structures::encode_located;

/// Searches that wait for the thread. A plugin has few open, so only an instance with
/// hundreds of searching plugins fills it.
const QUEUE: usize = 1024;

/// One search, with the reply that waits for its answer.
pub(crate) struct Search {
    pub(crate) world: Searchable,
    pub(crate) structure: String,
    pub(crate) from: [i32; 3],
    pub(crate) radius: i32,
    pub(crate) reply: HostReply,
}

/// The way to the search thread. The default has none.
#[derive(Default)]
pub struct Locator {
    jobs: Option<SyncSender<Search>>,
}

impl Locator {
    /// Starts the thread; the answers go to the kernel through `link`. The thread ends when
    /// the locator is dropped.
    ///
    /// # Errors
    ///
    /// When the thread cannot start.
    pub fn new(link: EdgeLink) -> std::io::Result<Self> {
        let (jobs, waiting) = sync_channel(QUEUE);
        crate::kernel::spawn_thread("orewyn-locate", move || run(&waiting, &link))?;
        Ok(Self { jobs: Some(jobs) })
    }

    pub(crate) fn submit(&self, search: Search) -> Result<(), String> {
        match &self.jobs {
            Some(jobs) => jobs
                .try_send(search)
                .map_err(|_| "the structure search is busy".to_owned()),
            None => Ok(()),
        }
    }
}

fn run(waiting: &Receiver<Search>, link: &EdgeLink) {
    for search in waiting {
        let answer = search.world.generator.locate_structure(
            &search.world.ctx,
            &search.structure,
            search.from,
            search.radius,
        );
        let mut reply = Box::new(search.reply);
        reply.bytes = encode_located(&answer);
        // A plugin waits for the reply, so a full queue is tried again.
        while let Err(back) = link.located(reply) {
            reply = back;
            thread::sleep(Duration::from_millis(5));
        }
    }
}
