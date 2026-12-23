# i0188. Items and orbs that lie loose

Status: accepted

## Context

Without entities for items, orewyn deleted what did not fit in an inventory, could not let players drop or give each other things, and paid experience without orbs. Block loot and player deaths need the same entities.

## Decision

A dropped item or an orb is an entity of the kernel's entity table with one more part: what it holds, its age and its pickup delay. So entity tracking shows it, and there is no second entity model. After the blocks of a tick, the kernel moves each one that lies in a loaded chunk of a running region with vanilla's gravity and drag through `vanilla:physics`, merges item stacks that touch, and lets players take what is within reach. It follows vanilla's pickup delays, reach, merge rule and lifetime of 5 minutes. Randomness comes from the tick and a counter, so a replay matches.

This replaces [ADR 0692](0692-furnaces-pay-experience-without-orbs.md): a furnace now drops orbs where the player stands.

## Consequences

Players drop, share and lose things as in vanilla, and block loot and death drops only need to call the kernel. Not yet as in vanilla: nothing is saved, so a stop loses what lies loose (entity files); water does not push items; every block has the friction of stone; orbs do not merge and do not mend; fire does not burn items.
