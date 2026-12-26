# ADR-0267. Environment damage is a kernel step that reads the blocks around a player

## Context

A block provider hears of players only for the blocks that react, and it cannot hurt anyone.

## Decision

- The kernel does it, as for melee ([ADR-0266](ADR-0266-melee-damage-is-a-kernel-pipeline-with-stage-events.md)). Once a tick it reads the blocks around each player's body and eyes by their names. Each hit goes through `orewyn:player/damage` and the same stages, without an attacker.
- The counters for fire, air and cold are the pure `kernel::combat::Exposure`, in vanilla's order. Vanilla's random one or two ticks of extra fire come from the age of the world, so a replay agrees.
- Falls are followed move by move and trust the client's ground flag, as vanilla does.
- A block that suffocates is one whose collision shape fills its cell, without glass, leaves, grates and mangrove roots, and with soul sand, mud, farmland and paths.
- An anvil or the tip of a stalactite that lands leaves a note for the players in its way. A stalactite's harm grows with the length it fell with, which is not saved: one saved in the air hurts as a short one.
- Magma burns by the block under the middle of the player, as every block that is stepped on, and a berry bush by a move of the player.
- Fire, air and cold are saved with the player under vanilla's `Fire`, `Air` and `TicksFrozen`.
- The block names are a list in the kernel. There is no contract for what a block does to who is in it until a second provider needs one.

## Consequences

- Protection plugins stop environment damage as they stop hits.
- A new hurting block is a change to the kernel; a plugin's own block cannot hurt this way.
- A client can spare itself fall damage by lying about the ground, as on a vanilla server.
- The fall distance is not saved.
