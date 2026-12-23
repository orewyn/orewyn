# 0184. Sibling advancements are laid out in identifier order

Status: accepted

## Context

The client is told where to draw each advancement. Vanilla computes this with a tidy tree layout over a set of children in identity-hash order, so the order of siblings differs between runs.

## Decision

orewyn uses the same layout with children in identifier order. With vanilla's child sets sorted the same way, the positions of the 26.4.1 advancements are identical.

## Consequences

The advancement screen looks the same on every start, but not necessarily the same as on a given run of a vanilla server.
