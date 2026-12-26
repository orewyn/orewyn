# 0208. The block behaviour contract

Status: accepted; [ADR i1532](i1532-plugins-give-blocks-their-behaviour.md) says how a plugin gives blocks their behaviour

## Context

Placing and breaking blocks (breaking and placing milestone) needs per-block rules: the state that an item places, what a block does when a neighbour changes, and what it stands on. Fluids (fluids and portals milestone), redstone (redstone milestones) and the remaining blocks (weather and sleep milestone) add rules later, and plugins should be able to add blocks. The kernel must not know vanilla's blocks.

## Decision

- The trait `orewyn_shared::world::behaviour::BlockBehaviour` is the contract: `claims`, `place`, `update_shape`, `neighbour_changed` and `traits`. It is shared and routed by block: a world holds a list of providers, and the first that claims a block answers for it. For placement the providers are asked in turn until one knows the item.
- `vanilla:blocks` is the crate `orewyn-blocks`, native. It claims `minecraft:*` and is added to every world that loads chunks. Providers that an embedder adds (`WorldProviders::block_behaviour`) are asked first.
- One module for each family of blocks, chosen by the Java class of the block. `coverage.txt` lists every class with its family and, where behaviour is missing, the milestone that adds it; a test fails for a class that is not listed.
- Support rules of plants are the ones of world generation (`orewyn_vanilla_gen::features::can_survive`), so there is one source.
- Items map to blocks through `reports/behaviour.json`, which `crates/orewyn/java/BehaviourReport.java` writes from the server's classes, with the hardness of every state.

## Consequences

A new family is one file and one row. Only native code can provide behaviour: the trait is called inside neighbour chains on the tick thread, and no WebAssembly binding exists for it. A WIT form of the contract can follow when a plugin needs to add blocks; it needs a batched call, because one call for each neighbour update is too slow. `orewyn-blocks` depends on `orewyn-vanilla-gen` for the state registry, tags and survival rules.
