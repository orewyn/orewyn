# ADR-0125. Loot rolls use vanilla's random sources

## Context

A seed has to give vanilla loot.

## Decision

- A roll takes any source through the trait `LootRandom`, which every `RandomSource` of `vanilla::worldgen` implements. A loot seed other than 0 means `LegacyRandom`; else the caller passes the table's named sequence.
- `RandomSequences` makes each sequence as vanilla does (seed, salt, ID hash, mix) and keeps its state across rolls.

## Consequences

Drops match the Java server for a seed and for a world's sequences. The sequences are not saved.
