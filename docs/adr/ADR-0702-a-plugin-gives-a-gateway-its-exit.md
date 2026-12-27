# ADR-0702. A plugin gives a gateway its exit

## Context

[ADR-0677](ADR-0677-the-core-carries-through-end-gateways.md) leaves finding the exit of a new gateway to a plugin. Vanilla finds it at once, but a plugin needs more than one tick: it reads chunks far away and may build an island there.

## Decision

- A player, an entity or an ender pearl in a gateway with no exit raises `orewyn:world/gateway`, when a plugin watches it. The event has no field: a plugin reacts to it.
- What entered waits for 60 seconds, at most 64 travellers at a gateway. The gateway raises the event once for each wait.
- A plugin gives the exit by writing the block entity of the gateway (`Ctx::set_gateway_exit`, which uses `host:blocks/write`). The core sends what waits there when it sees the exit. No new host call is needed, and the exit is saved with the chunk.
- An ender pearl is held in the gateway while it waits. A player and an entity move as they like, and go through from wherever they are.
- Entities that ride or carry a rider stay, as do the ender dragon, the wither, hanging entities, end crystals, lightning bolts and fishing bobbers. An entity that went through rests for 300 ticks outside a gateway.

## Consequences

- With no plugin a gateway without an exit does nothing.
- A plugin still cannot stop or redirect a travel through a gateway that has an exit.
- This replaces the parts of ADR-0677 that keep entities out and that leave the wait for an exit open.
