# 0692. Furnaces pay experience without orbs

Status: superseded by i0188

## Context

Vanilla counts the recipes that a furnace did. A player who takes from the output, or who breaks the furnace, gets their experience as orbs, which fly to a player and are picked up. orewyn has no orb entities yet.

## Decision

The player who takes from the output gets the points at once, rounded per recipe as vanilla does: the fraction of a point is paid with that chance. The count is then cleared. The chance comes from the tick and the block position, so a replay pays the same. A broken furnace pays nothing.

## Consequences

The amount matches vanilla, but no orbs are seen and no pickup delay applies. Orbs, their drop from a broken furnace and mending come with the entities.
