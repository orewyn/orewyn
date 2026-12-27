# ADR-0675. Player events apply when they arrive

## Context

[ADR-0582](ADR-0582-actions-apply-when-they-arrive.md) applies client actions between ticks, but holds every action back while a join, a leave, a client change or a console line waits for the tick.

## Decision

- Joins, leaves, abandoned logins, client changes, console and RCON lines and console completions are taken in where actions are: between two ticks and between two steps of a tick. A queued one unparks the kernel thread.
- The edge notes with each action how many events were queued before it. The kernel applies those events first, so the two queues keep the order that the edge gave them.
- Replies to plugins, cluster messages and management calls share the queue of the events. They wait for the tick and hold nothing back.
- A join event is posted to plugins when the join is taken in. What the actions of a batch raised is posted before a leave of that batch applies.
- `Input::Taken` holds the inputs of a batch in the order they were applied, actions and events alike. A replay feeds the events to the queue and takes them at the recorded point. The magic of the replay file is `OREWRPL3`.

The other decisions of ADR-0582 stand.

## Consequences

- A client change leaves the queue at once, so a player's share of the queue is free again sooner. The packet budget of the client bounds how many arrive.
- Plugin console commands and exertion events still wait for the tick.
- At the start of a tick, a player who leaves takes with them an action that a plugin watches and that arrived too late for a batch.
