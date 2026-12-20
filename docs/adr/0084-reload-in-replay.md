# 0084. A reload is an input of the replay

Status: accepted

## Context

A replay must give the same world ([ADR 0059](0059-the-replay-boundary-at-the-kernels-input.md)). A reload changes plugin code between ticks, so it is as much an input as a player's packet.

## Decision

- When the kernel applies a reload it records, in the tick that applied it (`reload` in the tick record), the files of the set: the bytes of each package that was added or changed (hex) and the name of each that was removed, plus the text of the config file when it changed. A refused or rolled-back set is not an input: it changed nothing.
- The replayer reads the same set from the record, runs the same checks and builds the same plan, and sends it to the kernel before the tick that recorded it. The plugin directory is not read again, so the replay depends only on the packages of the start and the recording.
- The headless kernel has no reload time budget: a budget measures the wall clock, which a replay does not have ([ADR 0059](0059-the-replay-boundary-at-the-kernels-input.md)). A set that was applied in the live run is applied in the replay.

## Consequences

The recording grows by the size of reloaded packages. Replays stay self-contained.
