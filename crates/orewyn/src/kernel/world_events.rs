//! The events of a world and its chunks: loaded, unloaded and generated
//! ([ADR i0521](../../../../docs/adr/i0521-world-and-chunk-events.md)).

use orewyn_shared::world::ChunkPos;

use crate::kernel::chunks::Report;
use crate::kernel::plugin::WorldEvent;
use crate::kernel::slot::PluginSlot;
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
