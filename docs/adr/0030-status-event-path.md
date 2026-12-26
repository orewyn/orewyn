# 0030. A minimal event path for the status ping

Status: accepted

## Context

The instance plugins milestone needs one event, the server list ping, to show that plugins work. The full event pipeline (states, bands, merge rules per field, an inspector) is the event pipeline milestone.

## Decision

- The ping is a request and a decision, not an event bus. The edge sends a request to the kernel; the kernel batches requests in the tick, calls each subscribed plugin once with all pings of the tick, merges the decisions and answers the edge.
- Merging is fixed for this event: each field has at most one plugin that declares it, so a winner is always defined. Two plugins that declare the same field stop the load ([ADR 0032](0032-status-event-fields.md)).
- The plugin interface has `ping-request` and `ping-decision` records in `wit/deps/orewyn-status/ping.wit`. The command buffer already has a `raise` command; the instance plugins milestone ignores it, because no event is raised by plugins.
- `ponytail:` this is a special case. In the event pipeline milestone the ping becomes the first event of the pipeline: the same records, the generic merge rules, and handler bands. The WIT records stay, so existing plugins keep working.

## Consequences

The ping waits for the next tick: a ping is answered after 0 to 50 ms plus the plugin time, even with no plugin. We accept this because the design says that decisions are made in the tick, and the edge can still answer with its defaults at once if a later milestone asks for it.
