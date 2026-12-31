# ADR-3475. A block hook names what changed

## Context

Vanilla blocks act on which neighbour changed, but the neighbour-change and shape hooks gave a plugin only the position of its own block.

## Decision

`neighbour-changes` and `shapes` carry two words for each start: the position, then the default state of the block that caused the update, or the side of the position on which the block changed. The SDK passes them to the handlers as `source: BlockState` and `side: Side`.

## Consequences

- Every plugin with such a handler adds the argument and builds again.
- As in vanilla, after a block was set `source` is the block that was there before.
- `source` names a block, as vanilla's `neighborChanged` does, so its properties are those of the default state and not those of the block in the world.
