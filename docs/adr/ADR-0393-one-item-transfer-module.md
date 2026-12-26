# ADR-0393. One module holds the rules of moving items between containers

## Context

Hoppers, droppers, the crafter and hopper minecarts move items without a player, both in a running instance and in the simulated world of the recorded cases.

## Decision

- `kernel::inventory::transfer` holds the rules once: the slots that each side of a container reaches, what each takes and gives, and the hopper tick.
- It reaches the world through the `Store` trait, implemented for the running instance and for the simulation.
- Hoppers are listed by world in the order they were added, which is their tick order. Each has a block entity from the start, so that a loaded chunk finds it again.

## Consequences

- Hoppers do not sleep, and their cooldown is not saved.
