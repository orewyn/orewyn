# ADR-0486. Client events carry their arrival

## Context

Telling automated or too fast input apart needs time finer than the tick, and a tick's output must not depend on the clock, or a replay differs ([ADR-0052](ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

## Decision

- The instance notes when it gets each client action, as it queues it for the kernel.
- When the kernel takes the actions at the start of a tick, each gets its arrival: the microseconds since the kernel took the actions of the tick before. It is part of the recorded input.
- `client-event` carries it as `arrival: option<u32>`. An event that a client's action raises later carries that action's arrival; an event that no client message raised carries none. A client cannot set the value.
- The SDK gives it as `Ctx::arrival`, not as a field of each typed event.
- The value is not cut at 50000, as a long tick takes its actions late.

## Consequences

- Within a tick, two events differ by their real distance at the instance. Across ticks, add about 50 ms per tick; pacing is not exact.
- Behind a proxy it is when the game instance got the action, so it holds the jitter of the link.
- Events with their own body, such as `break-block`, `place-block`, the item events and `player-change`, carry none.
