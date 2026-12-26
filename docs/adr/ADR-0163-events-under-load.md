# ADR-0163. Events are one pointer, records hold numbers and the catalogue is shared

## Context

A watched event such as `orewyn:player/move` happens a thousand times in a tick, and copies and name lookups cost more than the plugin call. The inspector's memory buffer ([ADR-0042](ADR-0042-the-inspector-format.md)) stays always on, because tests and the admin read what already happened.

## Decision

- `Event<S>` holds a `Box<Parts>` with the core and the work, and dereferences to it, so a state change copies 8 bytes. A test holds the size.
- The inspector numbers each name once. A record in the ring is plain data: keeping one clones nothing and dropping one frees nothing. Names come back when a record is read or goes to the file writer, so the file format does not change.
- The tick holds `Arc<Catalog>`; a reload swaps the pointer.
- The benchmark `load` reports the median tick for 100 and 1,000 players who each move once a tick.

## Consequences

An event costs one more allocation, which the saved copies outweigh.
