# ADR-0091. Client facts enter the kernel as recorded input

## Context

A plugin reads the client's brand, channels, settings, latency and flying state. A read of the edge's state would differ between a run and its replay ([ADR-0052](ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

## Decision

- The edge collects the brand, the registered channels (at most 128, [bounded in length](ADR-0608-registered-channels-are-bounded.md)) and the client settings in configuration, and sends them with the join.
- In play, the edge sends the kernel each change: the round trip of each answered keep-alive, settings sent again, and the flying flag. The kernel records each as input, so a replay feeds them back.
- `host:clients/read` gives `client-info` and `latency` (milliseconds, -1 before the first answer).

## Consequences

Plugins read client facts one tick late, and latency is as coarse as the keep-alive interval.
