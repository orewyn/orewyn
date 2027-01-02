# ADR-3749. Health checks have a listener of their own

## Context

An orchestrator must know whether an instance is alive and whether it takes players. The metrics endpoint answers while worlds load, says nothing of a hung tick, and shows player counts and plugin IDs to whoever reaches it.

## Decision

A `[health]` table turns on an HTTP listener with `GET /live` and `GET /ready`, off by default and on localhost, on a port of its own (9226). It shares the request handling and connection limits of the metrics endpoint, and runs on a thread of its own, so that it answers during a start and a stop.

`/live` answers 503 when a tick has run longer than `health.hung-after-ms` (15000), or the tick loop has ended after a panic. It has a limit of its own because `max-tick-time-ms` ends the process, so a probe would never see that limit pass.

`/ready` answers 503 while the instance starts or stops. A game or standalone instance is also unready while its tick is hung, a proxy while no linked game instance takes players, and a service instance while its storage does not answer within 2 seconds.

## Consequences

An admin whose probes come from another machine, as a kubelet's do, sets `health.bind` and can do so without exposing the metrics. There is no password. A second port is there to configure. A save after a panic leaves the instance alive, so that a probe does not cut it short.
