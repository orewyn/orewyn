# ADR-0368. World and chunk events, and the chunks a plugin keeps

## Context

Minigame and structure plugins need to hear a world or chunk load and to keep a chunk loaded. A tick loads hundreds of chunks, and a kept chunk costs memory and tick time.

## Decision

- Five events: `orewyn:world/loaded` and `unloaded`, `chunk-loaded`, `chunk-unloaded` and `chunk-generated`. They have no field to decide and no player. The `world-event` record of the plugin interface has `chunk`.
- A chunk is loaded when it reaches `full` and unloaded when it then leaves memory. It is generated when a generator takes it from below light to `full`, as vanilla counts it as new; a saved chunk that is only lit again is not.
- A chunk event that no plugin subscribed to is not made.
- `keep-chunk` and `release-chunk` of `host:worlds/manage` hold a ticket of the level of `/forceload` ([ADR-0321](ADR-0321-chunk-tickets.md)). It belongs to the plugin, is not saved, and goes when the plugin is disabled or removed or the world unloads. A chunk that several plugins hold stays until the last one lets go.
- A plugin holds at most 256 chunks over all worlds, a fixed limit.

## Consequences

A reset and a world unload drop chunks without a `chunk-unloaded` for each; `reset` and `unloaded` stand for them, and the chunks of a reset world are told loaded again.
