# i1461. The link carries the trace context of a login

Status: accepted

## Context

A login through a proxy does its work in up to three instances. Each one made its own trace, so an admin could not tell which parts belonged to one player.

## Decision

- **The messages that ask for work carry a `traceparent`** ([W3C Trace Context](https://www.w3.org/TR/trace-context/)): the login and the join of a proxy, and the claim of a game instance. `tracestate` is not sent, since orewyn sets none.
- **The field is left out when the sender exports no trace**, so a cluster without traces sends the same bytes as before.
- **The link version goes to 18.** The field is not held back from an older link: a peer of version 17 or lower skips a named field that it does not know.
- **Each instance samples by its own `otlp.traces-sample-ratio`**, as for a `traceparent` over HTTP. The ratio is applied to the trace ID, so equal ratios take the same traces.
- **A switch between game instances starts no trace.** A span for it can come with its own issue.

## Consequences

- One trace shows where the time of a join went, up to the wait for the player's data.
- Different sample ratios in one cluster give traces with parts missing.
- A later message that asks for work carries the field in the same way.
