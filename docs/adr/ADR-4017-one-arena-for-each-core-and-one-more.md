# ADR-4017. The binary caps the arenas of glibc at one for each core and one more

## Context

[ADR-0722](ADR-0722-glibc-arenas-are-capped.md) capped the arenas at half of the cores. Busy threads then share an arena and wait for its lock, which makes one allocation many times as costly as with one thread.

## Decision

On Linux with glibc, `orewyn` sets `MALLOC_ARENA_MAX` to one more than the number of cores, the one more for the main thread, which holds an arena of its own. An operator's `MALLOC_ARENA_MAX` or `GLIBC_TUNABLES` stays, and so does the rest of ADR-0722: the binary starts itself again with the setting, and the trim threshold stays the operator's.

This number is the smallest cap at which as many busy threads as cores do not wait for each other. It is the fastest choice measured that keeps peak memory within a tenth of the cap of half the cores. mimalloc, glibc's own default and two arenas for each core take more memory than that, and a lower trim threshold makes threads wait in the allocator.

## Consequences

Peak memory is a few percent higher than with ADR-0722 on four cores. On machines with many more cores the cap is about twice that of ADR-0722, and what that costs in memory is not measured. Threads beyond one for each core still share arenas.
