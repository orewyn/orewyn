# ADR-0753. Plugins take experience and add levels

## Context

A plugin could give points and set the level or the progress, but not take points or add levels (issue #2099). It had to work out a loss from `vitals`, which are as the last tick left them, and could not change the total.

## Decision

- `host:players/change` gets `add-experience`, which takes a signed amount and whether it counts levels, as `orewyn:player/experience` does.
- The kernel counts it as vanilla does: taken points leave the total, and taking more levels than there are empties the bar. A level is at most 2147483647.
- A plugin that watches `orewyn:player/experience` is asked first, as for a gift.
- `give-experience` stays, so that no plugin breaks.

## Consequences

- Calls of one tick add up, because each is a difference and not a new value.
