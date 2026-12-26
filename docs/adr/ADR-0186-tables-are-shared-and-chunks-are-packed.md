# ADR-0186. Vanilla tables are read once and shared, and chunks are kept packed

## Context

Data that does not grow with the world must not grow with the worker count, and a generator leaves unused entries in the palettes it writes.

## Decision

- Data that depends only on the vanilla files is read once for the process, shared, and stored in the form that is used.
- `BlockRegistry` is a handle on shared tables: a clone never copies. States with equal properties share one `Properties` list, and each name and value is stored once.
- Reports are read with typed deserialisers, entry by entry, never as a `serde_json::Value` of the whole file.
- A chunk is kept in its smallest form. `PalettedContainer::pack` drops unused palette entries and moves to the storage that vanilla's rules give. The kernel calls `Chunk::pack` on what a generation step returns, for every generator. A container has no lookup table: a palette has at most 256 entries, and a write looks through it.
- A dimension keeps at most 64 region files open and closes the one used longest ago. Every write is synced when it is made, so closing loses nothing.
- The allocator is not tuned in code. The instance forbids `unsafe`, so `MALLOC_ARENA_MAX=2 MALLOC_TRIM_THRESHOLD_=131072` is the operator's setting.

## Consequences

Shared tables live as long as somebody holds them.
