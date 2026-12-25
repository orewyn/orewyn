# i1303. Squids move by jets

Status: accepted

## Context

A squid neither walks nor swims along a path. `Squid` of 26.4.1 beats its tentacles, sets its
velocity to the way it wants in one half of the beat and lets a tenth of it go each tick in the
other. Its `travel` only moves by that velocity, without the drag or the buoyancy of others.

## Decision

`SquidMind` keeps the beat and answers a step of it, `MobAction::jet`: the start of a stroke,
a push or a glide. The kernel applies it to the velocity of the entity, so a knockback lasts
until the next push, as in vanilla. `Mover::drifts` makes `vanilla:physics` only move the body
in water and pull it down out of it.

The mind learns who hurt it from `MobSenses::threat`, apart from `target`, which is whom an
angry mob goes for.

## Consequences

No path search is spent on squids. A squid does not steer around blocks: like vanilla's, it
slides along them until it turns.
