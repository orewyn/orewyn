# ADR-0510. Squids move by jets

## Context

A squid neither walks nor swims along a path: it sets its velocity in one half of its tentacle beat and lets a tenth go each tick in the other, without the drag or buoyancy of others.

## Decision

- `SquidMind` keeps the beat and answers a step of it, `MobAction::jet`: the start of a stroke, a push or a glide. The kernel applies it to the entity's velocity, so a knockback lasts until the next push.
- `Mover::drifts` makes `vanilla:physics` only move the body in water and pull it down out of it.
- The mind learns who hurt it from `MobSenses::threat`, apart from `target`, whom an angry mob goes for.

## Consequences

A squid searches no path and does not steer around blocks.
