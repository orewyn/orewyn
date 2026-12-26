# i1602. Actions apply when they arrive

Status: accepted

## Context

The kernel slept until the next tick and took in client actions only at its start. A player who broke a block reached a second player after up to 50 ms, 25 ms on average, with an idle instance.

## Decision

- Between two ticks the kernel thread waits for the edge as well as for the clock. A queued client action unparks it. It applies the actions, runs their events, applies what plugins ask for in answer and sends the changed blocks and acknowledgements.
- A running tick takes actions in too: between any two of its steps and before it sends. Looking costs one read of a counter.
- What a step raises is posted when that step ends.
- The tick number goes up when the next tick begins, so what is applied after tick 41 belongs to tick 41. What is counted in ticks stays in ticks.
- An action never overtakes a player event (join, leave, client change): while one waits, actions wait for the tick too.
- One batch is at most 256 actions, and none is taken in during the last 5 ms before a tick.
- A recording holds each such batch with its place in the tick (`Input::Taken`), and a replay takes it there.
- The arrival of an action ([ADR i1196](i1196-client-events-carry-their-arrival.md)) counts from when the kernel stopped taking actions for the tick before, so two values of one tick still compare.

Not taken in at once: joins, leaves, client changes, console lines, logins and status requests; exertion and plugin console commands; bus messages between plugins. They keep their place in the tick. What others see a body do (moves, swings, hurt) is still sent by the tracking pass once a tick, as vanilla clients expect.

## Consequences

`orewyn-bench reaction` measured a broken block reaching a second player on an idle instance (release build, 4 cores, 60 blocks): median 25.1 ms and 95th percentile 48.3 ms before, 0.6 ms and 0.8 ms after. An instance with nobody online used the same CPU: 20 and 18 clock ticks in 30 s.

A busy instance wakes the kernel thread once for each burst of packets. A plugin may now hear several events between two ticks, and a change it asks for in an event applies before the simulation of the tick and no longer after it.
