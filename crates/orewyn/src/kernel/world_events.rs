//! The events of a world and its chunks: loaded, unloaded and generated
//! ([ADR i0521](../../../../docs/adr/i0521-world-and-chunk-events.md)).

use orewyn_shared::world::ChunkPos;

use crate::kernel::chunks::Report;
use crate::kernel::pipeline::jobs::Job;
use crate::kernel::plugin::WorldEvent;
use crate::kernel::slot::PluginSlot;
use crate::kernel::tick::State;
use crate::plugin::contracts::Handle;

/// The event of a world loading.
pub(crate) const LOADED: &str = "orewyn:world/loaded";
/// The event of a temporary world unloading.
pub(crate) const UNLOADED: &str = "orewyn:world/unloaded";
/// The event of a chunk becoming ready.
const CHUNK_LOADED: &str = "orewyn:world/chunk-loaded";
/// The event of a chunk leaving memory.
const CHUNK_UNLOADED: &str = "orewyn:world/chunk-unloaded";
/// The event of the generator finishing a chunk.
const CHUNK_GENERATED: &str = "orewyn:world/chunk-generated";

/// An event of `world` with no player.
pub(crate) fn of(event: &'static str, world: &str, chunk: Option<ChunkPos>) -> WorldEvent {
    WorldEvent {
        event,
        // No player: a handle that is never live.
        player: Handle {
            slot: u32::MAX,
            generation: 0,
        },
        world: world.to_owned(),
        region: None,
        other: String::new(),
        entity: None,
        chunk: chunk.map(|c| [c.x, c.z]),
    }
}

/// Raises the events of the chunks that changed. A tick loads hundreds of
/// chunks, so an event that no plugin subscribed to is not made.
pub(crate) fn chunks(
    slots: &[PluginSlot],
    pending: &mut Vec<WorldEvent>,
    world: &str,
    report: &Report,
) {
    let lists = [
        (CHUNK_GENERATED, &report.generated),
        (CHUNK_LOADED, &report.ready),
        (CHUNK_UNLOADED, &report.unloaded),
    ];
    for (event, chunks) in lists {
        let heard = |s: &PluginSlot| s.on && s.manifest.events.contains_key(event);
        if slots.iter().any(heard) {
            pending.extend(chunks.iter().map(|&c| of(event, world, Some(c))));
        }
    }
}

impl State {
    /// Tells the copies of a world that unloads, which end before the next
    /// tick. The other copies hear it in the next tick.
    pub(crate) fn tell_unload(&mut self, world: &str) {
        let jobs = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.on && s.world.as_deref() == Some(world) && s.region.is_none())
            .filter(|(_, s)| s.manifest.events.contains_key(UNLOADED))
            .map(|(slot, _)| {
                let events = vec![of(UNLOADED, world, None)];
                Job {
                    slot,
                    fill: Box::new(move |input| input.events = events),
                }
            })
            .collect();
        for (i, result) in self.run_jobs(jobs) {
            if let Ok(out) = result {
                // ponytail: an event that the copy raises here is dropped with it.
                // Upgrade path: defer it to the next tick.
                drop(self.accept(i, out));
            }
        }
        self.pending_events.push(of(UNLOADED, world, None));
    }
}
