# 0172. Loot random sources

Status: accepted

## Context

The milestone asks that random sequences follow vanilla, so that a seed gives vanilla loot.

## Decision

- A roll takes any source through the trait `LootRandom`, which every `orewyn_vanilla_gen::random::RandomSource` implements. A loot seed other than 0 means `LegacyRandom`; else the caller passes the table's named sequence.
- `RandomSequences` makes each sequence as vanilla does (seed, salt, ID hash, mix) and keeps its state across rolls.
- The mix function is the same as in `orewyn-vanilla-gen`, where it is private, because that crate is being rewritten.

## Consequences

Drops match the Java server for a seed and for a world's sequences. The sequences are not saved yet: that needs the state words of `XoroshiroRandom`, and belongs to the world save.
