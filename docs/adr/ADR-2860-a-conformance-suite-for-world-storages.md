# ADR-2860. A conformance suite for world storages

## Context

The trait `WorldStorage` has four built-in providers, and each was tested in its own way. No plugin can provide storage ([ADR-0476](ADR-0476-storage-is-not-a-plugin-contract.md)), so the SDK harness cannot test one.

## Decision

- The crate `orewyn-storage-conformance` holds the suite. It depends on the trait and the chunk model only.
- A provider states what its format cannot hold. The suite fails when such a part is kept or when `losses` does not report it, and when another part is lost or reported.
- The crash case runs the calling test again in a child process, kills it in a write, and loads the world. Each chunk must be as one save or another left it.
- Whoever implements the trait in Rust can run the suite. It is not part of what the stable release promises to plugin authors.

## Consequences

The crash case kills a process. What the process wrote stays in the page cache, so it finds writes that a crash tears and not a missing sync. A kill that misses the write passes, so one green run does not prove a provider safe. Anvil saves the statuses `noise` and `surface` as `biomes`, which vanilla makes again: the suite checks partly generated chunks at `features`.
