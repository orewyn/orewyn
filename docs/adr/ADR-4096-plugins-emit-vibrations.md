# ADR-4096. Plugins emit vibrations and show teleport particles

## Context

A plugin that teleports a player, as the chorus fruit of `fallow:hunger` does, could neither make sculk listeners hear it nor show the portal particles that vanilla shows. [ADR-0694](ADR-0694-a-kernel-service-for-vibrations.md) gave plugins only the listening side of the vibration service.

## Decision

A new contract `host:vibrations/emit`, guarded by `host:vibrations/write`, queues vibrations that the kernel makes in the same tick, with the same rules as its own. `host:display/write` gets `teleport-particles`, which sends entity event 46 to the player and to those who see them. `Vibration` gets `Teleport`, with vanilla's frequency 14.

## Consequences

A plugin makes at most 1,024 vibrations a tick. The kernel makes no teleport vibration of its own. A plugin built with an older SDK cannot decode a `Heard` of a teleport and drops that tick's list.
