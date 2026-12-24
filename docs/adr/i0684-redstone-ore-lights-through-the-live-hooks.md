# i0684. Redstone ore lights through the live hooks

Status: accepted

## Context

Redstone ore lights when something hits, clicks or steps on it. It gives no signal. Hitting and clicking already reach blocks through the live hooks of the kernel ([ADR i0234](i0234-redstone-runs-inside-the-kernel-writer.md)); only `vanilla:redstone` implements them. Stepping on a full block had no hook: `entityInside` needs an entity to reach into the block.

## Decision

`vanilla:redstone` takes redstone ore as a kind of its own, with no signal, and lights it from `attack`, `use_block` and a new hook `step_on`. The kernel calls `step_on` for the block 0.2 below a player, as vanilla does, when a movement packet says that the player is on the ground and the player neither sneaks nor spectates. The random tick that puts the ore out is in `vanilla:blocks`, with the other random ticks, so ore that is saved lit goes out without `vanilla:redstone`.

## Consequences

Later blocks that react to a step, such as turtle eggs, use `step_on`. Items and mobs do not call it yet; they need it when their movement reaches the live blocks. Redstone ore depends on `vanilla:redstone` to light, which a second set of hooks in `vanilla:blocks` would avoid at the cost of two live providers.
