# 0216. Events under load: pointers, numbered names and one catalogue

Status: accepted

## Context

A plugin that watches `orewyn:player/move` turns every move packet into an event. With 1,000 players that is 1,000 events in a tick. `cargo bench -p orewyn-host --bench load` measures this tick in the headless host, and a sampling profile of it showed where the time went that was not the plugin call:

- The inspector's memory buffer is always on ([ADR 0049](0049-the-inspector-format.md)). Each event writes six state records. Each record looked two names up in an ordered set, cloned two shared strings, and dropped two when the ring pushed the oldest record out: 20 % of the tick.
- An event is a value that moves through typed states ([ADR 0044](0044-typestate-events.md)). It held its identity, input and decisions inline, several hundred bytes, and moved about ten times on its way to Done: 18 % of the tick was `memcpy`.
- `run_tick` cloned the whole event catalogue, a map of every event definition, once a tick, whether or not an event was raised.

The same profile showed that the host's `events` benchmark, which claimed to compare one ping at a time with a batch, sent one ping at a time in both halves: it built the futures of the batch and polled them one after another.

## Decision

- **An event is one pointer.** `Event<S>` holds a `Box<Parts>` with the core and the work, and dereferences to it. A state change and a push to a list copy 8 bytes. `into_core` and `into_parts` take the parts out. A test holds the size.
- **A record holds numbers, not names.** The inspector numbers each name once. A record in the ring is plain data: keeping one clones nothing and dropping one frees nothing. The last four names are checked before the map, because events come in runs of one type and one world. Names come back when a record is read or goes to the file writer, so the format of ADR 0049 does not change.
- **The catalogue is shared.** The tick holds `Arc<Catalog>`; a reload swaps the pointer.
- **The load is a benchmark.** `load` reports the median tick for 100 and 1,000 players who each move once a tick: nobody watching, a query plugin, a plugin that reacts, a plugin that decides. `events` now spawns a task for each ping of the batch.

Not chosen: turning the memory buffer off until somebody reads it. Tests and the admin read what already happened, so the buffer must be on before the question is asked.

## Consequences

One watched move costs about 30 % less tick time (see [performance](../design/performance.md#the-tick-under-load)). An event costs one more allocation, which the moves it saves outweigh.

What the profile still shows, in order: the allocator (a third of the tick: the event type and the world are a new `String` for every event, then again for every plugin that sees it), the plugin call (a quarter), and the inspector (an eighth). The next step is to share event and world names instead of copying them, which changes `Core`, `New` and the wire types together.
