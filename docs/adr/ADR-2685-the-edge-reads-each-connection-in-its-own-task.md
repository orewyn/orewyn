# ADR-2685. The edge reads each connection in its own task

## Context

Each packet from a client costs the edge one wake-up of a task and one `read`. One sweep over all sockets for each tick, or io_uring, would cost less for each packet, and both change the design of the edge.

## Decision

- Each connection keeps its own Tokio task, which reads its socket when data arrives and handles every packet that has arrived.
- The edge does not read all sockets in a sweep. A sweep saves the wake-up but not the `read`, and holds each packet, also a keep-alive answer or a click, for up to a tick.
- The edge does not use io_uring. It needs `unsafe` code or a second runtime, and the Tokio path must stay for the platforms that do not have it.
- Work to make the network threads cheaper goes into what the edge sends: fewer writes, and packets that are encoded once for all their receivers.

The question is open again when reading costs more of a player's CPU than sending does, in a scenario with players who see each other, or when Tokio reads sockets through io_uring in its stable API.

## Consequences

One wake-up and one `read` for each packet is the floor of the inbound cost.
