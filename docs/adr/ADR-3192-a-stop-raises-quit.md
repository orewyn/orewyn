# ADR-3192. A stop of the instance raises quit

## Context

A stop disconnects every player, and vanilla counts it as a leave. A plugin that counts in Orewyn's place, or that keeps data until a player leaves, hears nothing of it unless an event is raised.

## Decision

- A stop of the instance raises `orewyn:player/quit` for each player who is online, as a leave does. [ADR-1619](ADR-1619-plugins-hear-what-a-player-did.md) says that a stop raises none; this record replaces that sentence.
- The events are posted before the save, so a write in the handler is saved.

## Consequences

A stop waits for the `quit` handlers. A handler that traps or passes its deadline does not stop the save.
