# i1172. A tamed animal keeps its owner and its order

Status: accepted

## Context

A tamed animal belongs to a player and may be told to sit. Both must survive a chunk or the instance loading again, also in a world that vanilla reads or wrote. An entity's `owner` in the kernel already means the plugin that spawned it, and an item or a projectile saves an `Owner` of its own.

## Decision

The owner and the order are one value, `Tame`, on the kernel's entity and on the saved entity, apart from what the mob's mind keeps. It is written as vanilla's `Owner` and `Sitting`, and read only where both are there, as vanilla writes `Sitting` for every animal that can be tamed. The mind hears whether it sits and where its owner is, never who that is. A use orders only with the main hand, because a client that predicts a pass sends the off hand too, which would order twice.

## Consequences

Cats and parrots need only the item that tames them. Horses, which vanilla tames otherwise, save no `Sitting` and are not read as `Tame`. The kernel, not the mob, decides what a use of a tamed animal does.
