# ADR-0130. Torch burnout is kept for each world

## Context

Vanilla torch burnout counts the recent toggles of the whole world, and a comparator stores its output in a block entity.

## Decision

The redstone engine stores nothing. The host keeps a `TorchToggles` for each world and the comparator outputs with the blocks. The toggle history is not saved, as in vanilla.

## Consequences

A replay gives the same circuit state.
