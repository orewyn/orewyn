# ADR-0597. A plugin reads the values that argument text holds

## Context

A plugin command gets components, items, particle options and item predicates as checked text, and has to turn them into the values that the SDK's calls take.

## Decision

- `host:registry/read` `snbt` reads one SNBT value with the instance's reader and gives it as network NBT, so there is one SNBT reader. The import takes at most 32 KiB, the reader bounds the nesting, and nothing is kept or logged. The SDK (`orewyn::values`) builds a `Text`, an `Item`, a `Particle` and an `ItemPredicate` from it.
- `<x:item>` takes vanilla's `item[components]`, which the instance passes on after it checked the item's ID.
- A predicate is matched in the plugin. It sees the components that differ from the item's defaults, and the sub-predicates `count`, `damage` and `custom_data`. It refuses the others and never guesses.

## Consequences

- A plugin that parses needs `host:registry/read`, and `host:blocks/read` where it parses particles.
- Vanilla's `selector`, `score` and `nbt` components, `!component`, item and vibration particles and the other sub-predicates are refused.
