# ADR-2884. The ender dragon flies and is hit in parts

## Context

The mind of the dragon is a plugin's ([what the core is](../design/core.md)), but only the core can give it a body: a client numbers the eight parts of a dragon after the dragon's own ID and hits those, and no block stops a dragon.

## Decision

- The dragon is a body that a drive moves. No block, fluid or push of a mob stops it, it does not suffocate and nothing knocks it back. It hovers until a drive moves it. A tick of input adds 0.06 to its speed, and the air leaves 0.91 of the speed. As in vanilla, its head is behind its yaw, so a drive moves it head first with a negative `ahead`.
- The edge gives each entity 16 client IDs. An attack on the ID that is 1 to 8 past a dragon's own is an attack on a part, and 1 and 2 are the head and the neck.
- A hit on the head or the neck counts whole. Every other hit, also one that names no part, is `amount / 4 + min(amount, 1)`, as `EnderDragon.hurt`. Arrows, tridents and thrown things meet the parts.
- A provider of mobs sets the look `phase`, by the names of vanilla's phases.

## Consequences

- The parts lie as those of a dragon that flies level and straight. Vanilla also bends them by how it climbed and turned.
- Client IDs of entities meet after 2^26 entity IDs.
- A dragon takes damage from everything. That vanilla's takes it only from players and explosions, and what a sitting dragon turns aside, is the mind's, by the event `orewyn:world/entity-damage`.
- The flight is not held to a recording.
