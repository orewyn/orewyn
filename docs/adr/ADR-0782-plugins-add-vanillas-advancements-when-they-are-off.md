# ADR-0782. Plugins add vanilla's advancements when they are off

## Context

Vanilla's advancements are gameplay behaviour that a plugin can take over, and [ADR-0392](ADR-0392-plugins-add-advancements.md) refuses every name in the `minecraft` namespace. Progress is saved by name, and vanilla has more advancements than one plugin keeps.

## Decision

- With `vanilla:advancements` on, a plugin is refused the `minecraft` namespace.
- With it off, a plugin adds under `minecraft:`, at most as many as vanilla has. These are counted apart from its other advancements.
- They pass the same checks as any added advancement.

## Consequences

- The names are not limited to vanilla's own.
- A vanilla advancement with a condition that cannot be checked is refused, as any other.
