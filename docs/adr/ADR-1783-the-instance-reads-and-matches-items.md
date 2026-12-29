# ADR-1783. The instance reads item text and matches item predicates

## Context

A predicate reads an item's default components, its tags and its registries, and a stored component has many written forms. A plugin has none of these, so matching it in the plugin ([ADR-0597](ADR-0597-a-plugin-reads-the-text-of-an-argument.md)) refuses most predicates and misses the defaults.

## Decision

- `host:registry/read` `written-item` reads item text as `give` does, so `[!component]` and every component work and are checked.
- `host:registry/read` `item-matches` reads an item predicate and tests one item: its defaults from the item report, with the changes of the stack. Values are compared in the stored form that the component codec gives.
- `orewyn::values` keeps the predicate as text. `ItemPredicate::matches` takes the `Ctx` and returns a `Result`.
- Particles of an item and vibrations are options of `orewyn::particles`. The kernel resolves the UUID of a vibration's entity when it shows the particle.

## Consequences

- One host call tests one item.
- A vibration to a UUID that nobody has is not shown.
- The `selector`, `score` and `nbt` parts of a text component stay refused.
