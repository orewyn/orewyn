# ADR-0544. The link carries the trace context of a login

## Context

A login through a proxy does its work in up to three instances, and one trace has to show which parts belong to one player.

## Decision

- The messages that ask for work carry a W3C Trace Context `traceparent`: the login and the join of a proxy, and the claim of a game instance. A later message that asks for work carries it the same way. `tracestate` is not sent.
- The field is left out when the sender exports no trace. A peer that does not know the field skips it.
- Each instance samples by its own `otlp.traces-sample-ratio`, applied to the trace ID.
- A switch between game instances starts no trace.

## Consequences

Different sample ratios in one cluster give traces with parts missing.
