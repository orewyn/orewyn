# ADR-0731. A level event outside a block hook is a cause of `host:blocks/write`

## Context

`host:blocks/level.effect` answers only while the host calls a claim, so a timer or a tick handler could not show what a vanilla client knows by number, such as a shattering eye of ender ([#2261](https://github.com/orewyn/orewyn/issues/2261)). The per-player calls of `host:display/write` would leave each plugin to find who is near.

## Decision

`host:blocks/write` gets `level-event`. It is a cause, as `bone-meal` is ([ADR-0369](ADR-0369-plugins-cause-what-vanilla-causes.md)): it applies at the end of the tick, shares the limit of 256 for each plugin and tick, and does nothing where no chunk is loaded. The instance sends it to the players near, as it does for the events of vanilla.

## Consequences

- A plugin that only shows effects asks for `host:blocks/write`, which also lets it change blocks.
- It raises no plugin event.
