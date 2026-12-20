# 0062. The `metrics` feature and the counting allocator

Status: accepted

## Context

The benchmark tool needs packet, byte and allocation counts from the instance, and the release binary must not pay for them.

## Decision

- Tick timing is always on: one clock read for each tick, kept in the kernel's stats.
- Packet and byte counters, and the counting allocator, compile in only with the `metrics` cargo feature of `loam-server`.
- Packet counters are local to each thread (one atomic each, registered once, flushed by the writer once a second). The allocator is `stats_alloc`'s wrapper of the system allocator, because Loam code has no `unsafe`; it counts with shared atomics. `ponytail:` shared atomics on the allocation path; upgrade to thread-local counters if the measured overhead matters.
- The report of 0.0.5 records the overhead of the feature on `core:connections`.

## Consequences

The benchmark binary differs a little from the release binary. The difference is measured and reported.
