# 0084. A reload is an input of the replay

Status: accepted

## Context

A replay must give the same world ([ADR 0059](0059-the-replay-boundary-at-the-kernels-input.md)). A reload changes plugin code between ticks, so it is as much an input as a player's packet.

## Decision

- When the kernel applies a reload it records, in the tick it applied it, the plugins of the set with the hash of their package ([ADR 0061](0061-the-stable-hash.md)), and whether it succeeded. A refused set is not an input: it changed nothing.
- The recording also keeps the package bytes of a reload (like the packages of the start), so the replay does not depend on the directory.
- The replayer applies the same set at the same tick, from the recorded bytes, and checks that it succeeds as it did.

## Consequences

The recording grows by the size of reloaded packages. Replays stay self-contained.
