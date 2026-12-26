# 0059. The replay boundary is the kernel's input

Status: accepted

## Context

Network timing is not deterministic, so a replay of packets would not give the same results.

## Decision

- The kernel records what it drains from the edge in each tick: joins with the profile, leaves, status requests and login requests with their neutral inputs, in order.
- Each tick ends with a digest of the kernel's outputs to the edge: the decision of each status and login request and the commands sent to players.
- A replay runs the kernel and the same plugin packages with no network and no tick pacing: it feeds the inputs of each tick and compares the digest of each tick.
- Network and edge problems reproduce through the seeded schedule of the swarm, not through the replay.
- Results of host imports that do not follow from the inputs (wall-clock reads) are recorded where they exist. As of the benchmark tool milestone, the kernel and the host read no wall clock into plugin results, and clippy's `disallowed-methods` keeps it so outside one clock module.

## Consequences

A replay covers the kernel and the plugins, which is where the determinism rules apply. A bug in the edge is not reproduced by a replay.
