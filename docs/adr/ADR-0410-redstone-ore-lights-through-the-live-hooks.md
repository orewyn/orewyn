# ADR-0410. Redstone ore lights through the live hooks

## Context

Redstone ore lights when something hits, clicks or steps on it, and gives no signal. Stepping on a full block needs a hook of its own.

## Decision

- `vanilla:redstone` takes redstone ore as a kind of its own, with no signal, and lights it from `attack`, `use_block` and the hook `step_on`.
- The kernel calls `step_on` for the block 0.2 below a player, as vanilla does, when a movement packet says that the player is on the ground and the player neither sneaks nor spectates.
- The random tick that puts the ore out is in `vanilla:blocks`, so ore saved lit goes out without `vanilla:redstone`.

## Consequences

- Items and mobs do not call `step_on`.
- Redstone ore needs `vanilla:redstone` to light.
