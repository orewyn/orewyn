# i0257. Sleep, beds and respawn points

Status: accepted

## Context

A bed and a respawn anchor change blocks, move players, keep a respawn point in the player data and skip the night. The counting of sleepers was in `orewyn::vanilla::rules`, which the kernel may not use.

## Decision

- The kernel handles a click on a bed or an anchor itself, before containers and block providers (`kernel/rest`), as it does campfires. The block's family only places and keeps the two halves of a bed.
- The counting moves to `orewyn_shared::world::sleep`, as the game rules and the world border did ([ADR 0663](0663-the-kernel-holds-the-game-rules.md)).
- A respawn point is part of the saved player, written as vanilla's `respawn` compound.
- A respawn whose point lies in a chunk that is not loaded takes the ticket of a portal traveller for that chunk and waits for it, at most 200 ticks.
- A sleeper is a part of its stance (pose and sleeping position), so tracking shows it to everyone without a packet of its own.

## Consequences

The Nether, the End and a vanilla dimension are told apart by their height, so a custom dimension type acts as the overworld until a world knows the environment attributes of its type (`bed_rule`, `respawn_anchor_works`). Plugins see and stop sleeping through events of their own ([ADR i0737](i0737-plugins-decide-sleep.md)).
