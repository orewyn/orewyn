# i0197. Environment damage is a kernel step that reads the blocks around a player

Status: accepted

## Context

The [combat milestone](../milestones/combat.md) asks for vanilla's damage from falls, fire, lava, drowning, suffocation, cactus, falling blocks, the void and freezing. Vanilla spreads these over the entity's tick and each block's `entityInside`. The block provider of orewyn hears of players only for the blocks that react, such as pressure plates, and it cannot hurt anyone.

## Decision

- The kernel does it, as for melee ([ADR i0196](i0196-melee-damage-is-a-kernel-pipeline-with-stage-events.md)). Once a tick it reads the blocks around each player's body and eyes by their names. Each hit goes through `orewyn:player/damage` and the same stages, without an attacker.
- The counters for fire, air and cold are the pure `kernel::combat::Exposure`, in vanilla's order. Vanilla's random one or two ticks of extra fire come from the age of the world, so a replay agrees.
- Falls are followed move by move and trust the client's ground flag, as vanilla does.
- A block that suffocates is one whose collision shape fills its cell, without glass, leaves, grates and mangrove roots, and with soul sand, mud, farmland and paths.
- An anvil or the tip of a stalactite that lands leaves a note for the players in its way. A stalactite's harm grows with the length it fell with, which is not saved: one that was saved in the air hurts as a short one.
- Magma burns by the block under the middle of the player, as for every block that is stepped on, and a berry bush by a move of the player.
- Fire, air and cold are saved with the player under vanilla's `Fire`, `Air` and `TicksFrozen`.
- Falling blocks stay no entities ([ADR 0630](0630-falling-blocks.md)).
- The block names are a list in the kernel. A contract for what a block does to who is in it waits until a second provider needs one.

## Consequences

- Protection plugins stop environment damage as they stop hits.
- A new hurting block is a match arm, not a provider change; a plugin's own block cannot hurt this way.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. A client can spare itself fall damage by lying about the ground, as on a vanilla server.
- Not built: rain, and the fall distance is not saved. The world border, left out here, hurts since [#351](https://github.com/orewyn/orewyn/issues/351), in the same step ([ADR 0710](0710-the-kernel-ticks-and-enforces-the-world-border.md)).
