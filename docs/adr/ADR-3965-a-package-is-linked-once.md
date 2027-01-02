# ADR-3965. The plugins of a package share the linking of its imports

## Context

Every plugin of a package runs the same component, and the host linked its imports for each of them. The 107 plugins of `fallow.wasm` spent more time in that than in any other part of the host's start.

## Decision

- The host reads the imports of a component once and checks each plugin's manifest against that list.
- It links the component once for a start or a reload, and the copies of every plugin of the package are made from that linking.
- An import that answers for one plugin takes the plugin from the store of the call, not from the linking.
- A component that imports `host:database/use` is linked for each plugin, because the queue of the database is the plugin's own.

## Consequences

- A new import must not capture the plugin or its manifest when it is linked. One that has to is linked for each plugin, as the database is.
