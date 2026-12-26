# i1728. A plugin reads the values that argument text holds

Status: accepted; follows [i1543](i1543-plugin-commands-run-where-they-stand.md)

## Context

A plugin command gets components, items, particle options and item predicates as checked text. The plugin could not turn them into the values that the SDK's calls take.

## Decision

- `host:registry/read` `snbt` reads one SNBT value with the instance's reader and gives it as network NBT. The SDK (`orewyn::values`) builds a `Text`, an `Item`, a `Particle` and an `ItemPredicate` from it. There is one SNBT reader, and the host gets one small call.
- `<x:item>` takes vanilla's `item[components]`, which the instance passes on after it checked the item's ID. Built-in commands are as before.
- A predicate is matched in the plugin. It sees the components that differ from the item's defaults, which is what a plugin reads of an inventory, and the sub-predicates `count`, `damage` and `custom_data`. It refuses the others and never guesses.

## Consequences

- A plugin that parses needs `host:registry/read`, and `host:blocks/read` where it parses particles.
- Vanilla's `selector`, `score` and `nbt` components, `!component`, item and vibration particles and the other sub-predicates are refused.
- The security questions ([standards](../design/security.md)): the import takes at most 32 KiB, the reader bounds the nesting, nothing is kept, queued or logged, and no key or listener.
