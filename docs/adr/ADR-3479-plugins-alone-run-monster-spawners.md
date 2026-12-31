# ADR-3479: Plugins alone run monster spawners

Status: accepted. Supersedes [ADR-0505](ADR-0505-spawners-count-down-in-the-live-state.md).

## Context

Monster spawners are vanilla behaviour, which Fallow owns ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)). `fallow:mobs/spawners` now runs them (orewyn/fallow#640), so the instance had a second copy.

## Decision

The instance ticks no spawner, and the part `vanilla:spawners` is gone. It keeps the block entity, the `block-entity-tick` hook, `spawn-natural`, `count-entities` and the spawn egg that sets a spawner's mob.

## Consequences

- A server without a plugin that runs spawners has spawners that spawn nothing.
- A `vanilla:spawners` entry in `[plugins]` does nothing and can be deleted.
