# 0340. Block entity data is a typed value until storage encodes it

Status: accepted

## Context

World generation fills block entities: a chest's loot table, a spawner's mob, a nest's bees. The data is NBT, and the type of each number is part of it. `orewyn-vanilla` must not depend on `orewyn-protocol`, which holds the NBT codec, and a second codec would be a copy.

## Decision

`orewyn_shared::world::Tag` is a typed value with the tag types of NBT, and `orewyn_shared::world::Compound` maps names to values. Generators build these. A crate that may use `orewyn-protocol` turns them into NBT: the server hands the encoder to the generator, as it does for structure data. Extracted data that keeps NBT types is JSON in which each value names its type (`{"long": 5}`), read by `Tag::from_json`.

## Consequences

The generator stays free of the protocol crate, and there is one NBT codec. A value passes through one more shape before it is bytes. A generator with no encoder has nowhere to put block entities, so the server must always give it one.
