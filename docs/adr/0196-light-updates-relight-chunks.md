# 0196. A block change relights whole chunks

Status: superseded by 0550

## Context

Light must follow a block change (breaking and placing milestone) and equal vanilla's. `vanilla:lighting` computes the light of one chunk from its 3 by 3 neighbours, and an oracle compares it with vanilla ([0112](0112-the-vanilla-light-engine-and-its-oracle.md)). Vanilla itself updates light with increase and decrease queues, which would be a second engine to check.

## Decision

- A block change whose old and new state differ in a light property (`Lighting::changes_light`) marks each chunk within 15 blocks of it.
- Each tick the kernel lights up to 9 marked chunks of a world again on the pool, with the same provider call as the first lighting, and sends `light_update` for the light sections that differ. A chunk that several changes mark is lit once.
- The number per tick is a constant, so the result does not depend on the worker count.

## Consequences

Light after an edit is the light that a new lighting of the edited chunks gives, with no second engine. It costs whole chunks: up to nine for one torch, on the tick thread's time. Under many edits light lags by ticks; the backlog is bounded by the number of loaded chunks. A chunk saved or unloaded while it waits keeps its old light. The upgrade path is vanilla's queues on the loaded light.
