# ADR-0260. Loose items and orbs are kernel entities

## Context

Players drop and give each other things, and block loot, player deaths and furnaces leave items and experience in the world.

## Decision

- A dropped item or an orb is an entity of the kernel's entity table with one more part: what it holds, its age and its pickup delay. Entity tracking shows it, and there is no second entity model.
- After the blocks of a tick, the kernel moves each one that lies in a loaded, active chunk with vanilla's gravity and drag through `vanilla:physics`, merges item stacks that touch, and lets players take what is within reach, with vanilla's pickup delays, reach, merge rule and lifetime of 5 minutes.
- Randomness comes from the tick and a counter, so a replay matches.
- A furnace pays experience as orbs, to the player who takes from the output, or dropped where a broken one stood. The points are rounded per recipe as vanilla does: a fraction of a point is paid with that chance, drawn from the tick and the block position.
