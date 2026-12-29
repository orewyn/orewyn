# ADR-2476. NBT is one crate

## Context

`orewyn-shared` and `orewyn-model` each had their own implementation of binary NBT. A plugin compiles the first and not the second.

## Decision

- NBT is the crate `orewyn-nbt` ([ADR-0693](ADR-0693-a-crate-for-each-concern.md)). It is `no_std` with `alloc` and depends on no other orewyn crate.
- `orewyn_model::wire::nbt` and `orewyn_shared::nbt` re-export it. The codec traits of the wire stay in `orewyn-model`.
- The decode error of the wire and the byte primitives that the NBT reader needs are in `orewyn-nbt`, and `orewyn_model::wire` re-exports them.
- The value types stay. `Nbt` is strict: modified UTF-8, unique names, one type for each list, 512 levels and a memory budget. `file::Tag` is the small form of plugins: UTF-8 read lossily, names as they come, 32 levels. `orewyn_shared::world::tag::Tag`, the typed value that a generator or a plugin hands over, such as the data of a block entity, stays in `orewyn-shared` and sorts its names.
- The binary form is written by one walk, the macro `orewyn_nbt::writer!`, which each value type expands with its string writer, its list element type and the order of its compounds. The readers share the byte cursor and the decoder of modified UTF-8, and keep a walk each: one walk over a trait was longer than the three.

## Consequences

- A change to what NBT writes is made once. A change to what it accepts is made in one crate, but still once for each value type; [#2562](https://github.com/orewyn/orewyn/issues/2562) makes `file::Tag` and `world::tag::Tag` one type, as [#2552](https://github.com/orewyn/orewyn/issues/2552) decided.
- A plugin compiles `orewyn-nbt` through `orewyn-shared`.
