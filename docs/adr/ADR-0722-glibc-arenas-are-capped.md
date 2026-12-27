# ADR-0721. The binary caps the arenas of glibc

## Context

[ADR-0186](ADR-0186-tables-are-shared-and-chunks-are-packed.md) left the allocator to the operator, because tuning it needs `unsafe`. Setting `MALLOC_ARENA_MAX` and starting the binary again needs none, and on four cores a cap of two took about 57 MiB, a tenth, off the peak of a pregeneration at the same speed.

## Decision

On Linux with glibc, `orewyn` sets `MALLOC_ARENA_MAX` to half of the cores, and two at the least, and replaces itself with itself, unless `MALLOC_ARENA_MAX` or `GLIBC_TUNABLES` already sets the arenas. This replaces the last decision of ADR-0186 for the arenas; the trim threshold stays the operator's.

## Consequences

The process keeps its id, its open streams and its arguments. Threads share fewer arenas, so lock contention can rise on many cores, which is not measured.
