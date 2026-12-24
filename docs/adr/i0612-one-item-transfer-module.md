# i0612. One item transfer module

Status: accepted

## Context

Hoppers move items between containers without a player, and droppers, the crafter and hopper
minecarts will do the same. The recorded cases run on a simulated world with no players, while a
running instance keeps burning furnaces in memory and shows open screens.

## Decision

`kernel::inventory::transfer` holds the rules of moving items once: the slots that each side of a
container reaches, what each takes and gives, and the hopper tick. It reaches the world through
the `Store` trait, with one implementation for the running instance and one for the simulation.
Hoppers are listed by world in the order that they were added, which is the order they tick in,
and each has a block entity from the start, so that a loaded chunk finds it again.

## Consequences

A recorded vanilla item sorter checks the code that players run. Not covered yet:

- Composters, chiseled bookshelves, decorated pots, jukeboxes, brewing stands and crafters take
  and give nothing.
- A full block above a hopper does not stop it from picking up items.
- Hoppers do not sleep and their cooldown is not saved.
