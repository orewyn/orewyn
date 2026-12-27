# ADR-0677. The core carries players through end gateways

## Context

Command blocks, maps and minigames use an end gateway with an exit as a teleporter. Finding the exit of a new gateway, with its island and the gateway back, is vanilla survival behaviour ([core](../design/core.md)).

## Decision

- The core carries players and ender pearls through a gateway that has an `exit_portal`, with vanilla's landing place, cooldown and beam. `vanilla:portals` does not turn this off, as it needs no linked world.
- A gateway travel uses the wait of portal travel: the chunks around the exit load before the player moves.
- The core does not give a gateway an exit. A plugin finds or makes it ([#2107](https://github.com/orewyn/orewyn/issues/2107)); what the SDK lacks for that is [#2115](https://github.com/orewyn/orewyn/issues/2115).
- A gateway raises no `orewyn:player/portal`, whose `to` names a world, and a gateway stays in its own.

## Consequences

- A plugin cannot yet stop or redirect a gateway travel.
- Mobs, items and vehicles do not go through.
