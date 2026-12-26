# ADR-0158. The block behaviour contract

## Context

Placing and breaking need per-block rules: the state that an item places, what a block does when a neighbour changes, and what it stands on. The kernel must not know vanilla's blocks.

## Decision

- The trait `orewyn_shared::world::behaviour::BlockBehaviour` is the contract (`claims`, `place`, `update_shape`, `neighbour_changed`, `traits`). It is routed by block: a world holds a list of providers, and the first that claims a block answers for it. For placement the providers are asked in turn until one knows the item.
- `vanilla:blocks` is native. It claims `minecraft:*` and is added to every world that loads chunks. Providers that an embedder adds (`WorldProviders::block_behaviour`) are asked first.
- There is one module for each family of blocks, chosen by the Java class of the block. `coverage.txt` lists every class with its family and where behaviour is missing; a test fails for a class that is not listed.
- The support rules of plants are those of world generation (`features::can_survive`), so there is one source.
- Items map to blocks through `reports/behaviour.json`, which `crates/orewyn/java/BehaviourReport.java` writes from the server's classes, with the hardness of every state.
- Plugins give blocks behaviour as [ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md) says. Blocks that change the world themselves use live hooks ([ADR-0279](ADR-0279-redstone-runs-inside-the-kernel-writer.md)).

## Consequences

A new family is one file and one row.
