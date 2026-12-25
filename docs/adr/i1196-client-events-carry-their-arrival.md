# i1196. Client events carry their arrival

Status: accepted

## Context

A plugin's time is the tick, so two clicks 5 ms apart and two clicks 45 ms apart look the same. A check for automated or too fast input has to tell them apart ([anti-cheat design](https://github.com/orewyn/assay/blob/main/docs/design/anticheat-learning.md#host-and-sdk-gaps)). A tick's output must not depend on the clock, or a replay differs ([ADR 0059](0059-the-replay-boundary-at-the-kernels-input.md)).

## Decision

- The instance notes when it gets each client action, as it queues it for the kernel.
- When the kernel takes the actions at the start of a tick, each gets its arrival: the microseconds since the kernel took the actions of the tick before. The number is part of the recorded input, so a replay gives the same one.
- `client-event` carries it as `arrival: option<u32>`. An event that a client's action raises later, such as a screen that a click opens, carries that action's arrival. An event that no client message raised carries none.
- The SDK gives it as `Ctx::arrival`, not as a field of each of the typed events, so no plugin code breaks when it is read nowhere.
- The value is not cut at 50000. A tick that ran long took its actions late, and cutting would hide the distance between them.

## Consequences

- Two events of one tick differ by their real distance at the instance. Across ticks, add about 50 ms per tick; the pacing of ticks is not exact.
- Behind a proxy the value is when the game instance got the action, so it holds the jitter of the link. `ponytail:` the upgrade path is that the proxy sends how long it held each action.
- Only `client-event` carries it. Events with their own body, such as `break-block`, `place-block`, the item events and `player-change` (sneak, sprint, glide, flight, settings), carry none.
- A recording grows by one number for each client action. No count that a client controls grows.
- A plugin compiled against the older contract has to be built again.

## Security

No new packet handler, host import that reads or writes, file reader, listener, queue or config key. A client cannot set the value: the instance measures it. It tells a plugin only what a plugin with the event already sees, at a finer grain.
