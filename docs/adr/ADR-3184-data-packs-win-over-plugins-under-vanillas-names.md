# ADR-3184. Data packs win over plugins under vanilla's names

## Context

With `vanilla:advancements` off, a plugin brings vanilla's advancements under `minecraft:` ([ADR-0782](ADR-0782-plugins-add-vanillas-advancements-when-they-are-off.md)), and a plugin's advancement won over a pack's of the same name ([ADR-0392](ADR-0392-plugins-add-advancements.md)). So a plugin brought back what a pack's filter hides, and a pack that a reload added could not replace what the plugin had added.

## Decision

- Under `minecraft:`, the data packs win over every plugin. If a pack gives a name, or a filter hides vanilla's advancement of that name, the plugin's advancement of the name is not in the catalogue.
- A pack's advancement that is left out, because it is broken or cannot be checked, wins too, as it does over vanilla's.
- `add_advancement` still succeeds. The plugin's advancement is kept, and shows after a reload that no longer has the pack.
- In other namespaces, the plugin's advancement wins, as before.

A call that lists the names a filter hides was rejected: each plugin would have to use it, and would still keep its earlier addition after a reload.

## Consequences

- What hangs below a hidden advancement is left out, as in vanilla.
- A filter takes away only the names that vanilla has. A plugin's other names under `minecraft:` stay.
