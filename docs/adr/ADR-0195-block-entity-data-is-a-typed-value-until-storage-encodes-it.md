# ADR-0195. Block entity data is a typed value until storage encodes it

## Context

Generators fill block entities with NBT, where the type of each number matters. `orewyn::vanilla` must not depend on the protocol, which holds the NBT codec, and a second codec would be a copy.

## Decision

`orewyn_shared::world::Tag` is a typed value with the tag types of NBT, and `orewyn_shared::world::Compound` maps names to values. Generators build these. Code that may use the protocol turns them into NBT: the instance hands the encoder to the generator. Extracted data that keeps NBT types is JSON in which each value names its type (`{"long": 5}`), read by `Tag::from_json`.

## Consequences

A generator with no encoder has nowhere to put block entities, so the instance must always give it one.
