# ADR-0747. Plugins drop experience as orbs

## Context

A plugin that runs a trade, a station or a mob of its own could only give points straight to a player (issue #2379). Vanilla drops orbs in the world.

## Decision

- `host:entities/write` gets `spawn-experience`, which drops points as orbs at a place. What it makes is the core's, as for the other things that [ADR-0692](ADR-0692-what-plugins-make-belongs-to-the-core.md) lets plugins make.
- The core splits the points into orbs of vanilla's sizes. A plugin does not choose the orbs.
- One call drops at most 32767 points.
- When to drop experience, and how much, is the plugin's.

## Consequences

- A call that drops 32767 points makes under 30 orbs, so the limit of 256 causes a tick bounds the orbs of a plugin.
- A plugin that drops more calls again.
- Orbs that a plugin drops are not told apart from others.
