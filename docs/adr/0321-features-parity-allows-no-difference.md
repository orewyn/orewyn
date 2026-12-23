# 0321. The features parity check allows no difference

Status: accepted. Supersedes [ADR 0212](0212-features-parity-is-a-ratchet.md).

## Context

[ADR 0212](0212-features-parity-is-a-ratchet.md) let each chunk differ by a recorded count while features were incomplete. With the order replay ([ADR 0310](0310-parity-replays-vanillas-decoration-order.md)) the overworld and the Nether of all three recorded seeds now match in every chunk, as the End already did.

## Decision

`features_parity` fails on any differing block. `baseline.txt`, `OREWYN_PARITY_STRICT` and `OREWYN_PARITY_BASELINE` are gone. What vanilla does after decoration stays out of the count, because it is the fluid step and not generation: a fluid that flowed into air or over a plant it breaks, a block that the flow waterlogged, and the bubble columns that block ticks made.

## Consequences

A regression of one block fails the check. A new recording can show a real gap in a chunk that no recording covered before; it is fixed, not allowed for.
