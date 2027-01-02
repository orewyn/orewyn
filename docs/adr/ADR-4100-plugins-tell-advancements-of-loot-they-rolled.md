# ADR-4100. Plugins tell advancements of loot that they rolled

## Context

`minecraft:player_generates_container_loot` is raised when Orewyn fills a container or a vehicle for a player. A suspicious block is no container: a plugin brushes it and rolls its one item itself, so no criterion counted it ([#4100](https://github.com/orewyn/orewyn/issues/4100)).

## Decision

`host:progress/write` gets `container-loot-generated`, which takes the player and the loot table, as [ADR-0681](ADR-0681-plugins-tell-advancements-of-an-eye-of-ender.md) does for an eye of ender.

## Consequences

The plugin says which table it rolled, and the host does not check that a roll happened, as with the other told triggers.
