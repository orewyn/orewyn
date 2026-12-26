# ADR-0052. Replay at the kernel's input

## Context

Network timing is not deterministic, so a replay of packets would not give the same results.

## Decision

- The kernel records what it takes from the edge, such as joins, leaves, status and login requests with their neutral inputs, in order.
- Each tick ends with a digest of the kernel's outputs to the edge.
- A replay runs the kernel and the same plugin packages with no network and no tick pacing, feeds the inputs and compares each digest.
- Host import results that do not follow from the inputs, such as wall-clock reads, are recorded where they exist. The kernel and the host read no wall clock into plugin results.

## Consequences

A replay covers the kernel and the plugins, where the determinism rules apply. A bug in the edge is not reproduced; network problems reproduce through the seeded schedule of the swarm.
