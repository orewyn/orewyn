# ADR-0582. Actions apply when they arrive

## Context

A kernel that takes client actions only at the start of a tick shows one player's act to another up to 50 ms late, also on an idle instance.

## Decision

- Between two ticks the kernel thread waits for the edge as well as for the clock. A queued client action unparks it. It applies the actions, runs their events, applies what plugins ask for in answer and sends the changed blocks and acknowledgements.
- A running tick takes actions in too, between any two of its steps and before it sends.
- What a step raises is posted when that step ends.
- The tick number goes up when the next tick begins, so what is applied after tick 41 belongs to tick 41. What is counted in ticks stays in ticks.
- An action never overtakes a player event (join, leave, client change): while one waits, actions wait for the tick too.
- One batch is at most 256 actions, and none is taken in during the last 5 ms before a tick.
- A recording holds each such batch with its place in the tick (`Input::Taken`), and a replay takes it there.
- The arrival of an action ([ADR-0486](ADR-0486-client-events-carry-their-arrival.md)) counts from when the kernel stopped taking actions for the tick before.
- Joins, leaves, client changes, console lines, logins, status requests, exertion and plugin console commands are not taken in at once. What others see a body do (moves, swings, hurt) is sent by the tracking pass once a tick.

## Consequences

A busy instance wakes the kernel thread once for each burst of packets. A plugin may hear several events between two ticks, and a change it asks for in an event applies before the simulation of the tick.
