# ADR-0136. Sibling advancements are laid out in identifier order

## Context

The client is told where to draw each advancement. Vanilla lays siblings out in identity-hash order, so it differs between runs.

## Decision

orewyn uses vanilla's tidy tree layout with children in identifier order. With vanilla's child sets sorted the same way, the positions are identical.

## Consequences

The advancement screen looks the same on every start, but not necessarily as on a given run of a vanilla server.
