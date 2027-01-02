# ADR-3764. A plugin runs the day at the rate of the clock

## Context

Orewyn's day stands until a plugin sets it, so a plugin that runs the day set it every tick. Each set is a jump, which told every player the time 20 times a second and raised `orewyn:world/settings-changed`.

## Decision

`host:worlds/manage.run-time` runs the day of a world for one tick, at the rate of its clock, which a paused clock ignores. It is no jump: it raises no event, and players hear the time once a second with that rate, so their clients count the day between. The kernel sends a rate of 0 one tick after the last call, and tells players at once when the rate changes.

## Consequences

- The plugin still decides whether the day runs, by calling or not, and how fast, by the rate of the clock. The call is not saved, so a day stops with its plugin.
- Worlds that share a clock advance once a tick, however many calls.
- `set-time` is still a jump that everyone hears at once.
