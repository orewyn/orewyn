# ADR-1990. The tick is an event that a plugin subscribes to

## Context

The host called a plugin every tick when its manifest had a query or its code had a tick system ([ADR-0662](ADR-0662-a-tick-system-runs-without-a-query.md)), so a plugin that only read its queries in event handlers cost a call every tick. Plugins move out of the tick, and one that is behind must not build up a queue of ticks ([ADR-0790](ADR-0790-plugins-run-on-threads-with-inboxes.md)).

## Decision

- The tick is the host event `orewyn:instance/tick`. It has no field, so there is nothing to decide. It carries the number of the tick and how many ticks it stands for.
- A plugin hears it if its manifest subscribes to it, or if `init` says that the code has a tick system. `#[orewyn::tick]` is such a system. A query alone calls nothing. This replaces the rule of ADR-0662.
- The event is not raised through the pipeline. It is in the call that each plugin gets at the end of the tick, after the events of the tick and its world step, and the plugin handles it after the other events and messages of that call.
- An inbox holds one tick event at most. While a plugin cannot take it, because it is paused or a late handler of its lane still runs, later ticks add themselves to it.
- `tick-input` has `ticked`, so `orewyn:plugin` is now 0.6.0.

## Consequences

- A plugin that relied on a query to be called each tick must subscribe to the event.
- `#[orewyn::tick]` no longer runs at the end of the other calls of the plugin, also not of those between two ticks.
- A late handler no longer makes the tick wait for the tick event of its lane. A reaction or a message for that lane still does, until the tick stops waiting for them.
- Packages built against `orewyn:plugin@0.5.0` do not load and are built again.
