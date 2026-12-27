# ADR-0688. Plugins pause a world clock and set its rate

## Context

A plugin reads how a day clock runs but cannot change it, so it cannot do what `/time pause`, `resume` and `rate` do in vanilla.

## Decision

- `host:worlds/manage` has `set-clock-rate` and `set-clock-paused`. They are settings of a world as [ADR-0367](ADR-0367-plugins-set-the-settings-of-a-world.md) describes, and a change raises `orewyn:world/settings-changed` as `time`.
- A rate is 0.00001 to 1000. Anything else is refused at the call.
- The calls change the clock, not the world: they are kept in the save's clock, and worlds that share it change together.

## Consequences

A paused clock stays paused when `advance_time` is on. With `advance_time` or `vanilla:daylight` off, the day stands whatever the rate is. The event names only the world of the call.
