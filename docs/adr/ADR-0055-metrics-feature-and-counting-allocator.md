# ADR-0055. Count allocations only with the metrics feature

## Context

The benchmark tool needs allocation counts, and the release binary must not pay for them.

## Decision

- Tick timing is always on: one clock read per tick.
- The counting allocator compiles in only with the `metrics` cargo feature. It is `stats_alloc`'s wrapper of the system allocator, because orewyn code has no `unsafe`.
- `ponytail:` it counts with shared atomics. Upgrade path: thread-local counters if the overhead matters.

## Consequences

The benchmark binary differs a little from the release binary.
