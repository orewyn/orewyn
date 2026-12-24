# i0521. World and chunk events, and the chunks a plugin keeps

Status: accepted

## Context

A plugin could not hear a world or a chunk load, and could not keep a chunk loaded. Minigames and structure plugins need both. A tick loads hundreds of chunks, and a chunk that stays loaded costs memory and tick time.

## Decision

- Five events: `orewyn:world/loaded` and `unloaded` for a world, and `chunk-loaded`, `chunk-unloaded` and `chunk-generated` for a chunk. They have no field to decide and no player. The `world-event` record of the plugin interface gains `chunk`.
- A chunk is loaded when it reaches `full` and unloaded when it then leaves memory. It is generated when a generator takes it from below light to `full`, which is when vanilla's spawn step counts it as new; a saved chunk that is only lit again is not.
- A chunk event that no plugin subscribed to is not made.
- A world that unloads tells its own copies at once, because they end with it; the other copies hear it in the next tick.
- `keep-chunk` and `release-chunk` of `host:worlds/manage` hold a ticket of the level of `/forceload` ([ADR i0415](i0415-chunk-tickets.md)). It belongs to the plugin, not to a copy, is not saved, and goes when the plugin is disabled or removed or the world unloads. A chunk that several plugins hold stays until the last one lets go.
- A plugin holds at most 256 chunks, over all worlds, as many as one `/forceload` takes. The limit is fixed, as those of timers and entities are.

## Consequences

- A region copy hears the chunks of its region. A world has no region when it loads or unloads, so a region copy hears neither, as with `reset`. A chunk whose region has ended is told to no region copy; that copy and its state ended with the region.
- A reset and a world unload drop chunks without a `chunk-unloaded` for each. `reset` and `unloaded` stand for them, and the chunks of a reset world are told loaded again.
- A copy that asks for more than the limit gets an error. Several copies of one plugin can pass that check in the same tick; the kernel then drops what is over and logs it.
- The plugin interface changed, so plugins must be built again.
