# ADR-0289. The kernel handles sleep, beds and respawn points

## Context

A bed and a respawn anchor change blocks, move players, keep a respawn point in the player data and skip the night.

## Decision

- The kernel handles a click on a bed or an anchor itself, before containers and block providers (`kernel/rest`). The block's family only places and keeps the two halves of a bed.
- The counting of sleepers is `orewyn_shared::world::sleep`.
- A respawn point is part of the saved player, written as vanilla's `respawn` compound.
- A respawn whose point lies in a chunk that is not loaded takes the ticket of a portal traveller for that chunk and waits for it, at most 200 ticks.
- A sleeper is a part of its stance (pose and sleeping position), so tracking shows it to everyone without a packet of its own.
- Plugins see and stop sleeping ([ADR-0419](ADR-0419-plugins-decide-sleep.md)).

## Consequences

The Nether, the End and a vanilla dimension are told apart by their height, so a custom dimension type acts as the overworld: the world does not know the `bed_rule` and `respawn_anchor_works` of its type.
