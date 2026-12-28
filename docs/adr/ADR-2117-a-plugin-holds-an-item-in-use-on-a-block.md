# ADR-2117. A plugin holds an item in use on a block

## Context

A plugin heard only the start of a use, so it could not run brushing, which goes on while the player holds the use key and looks at the block ([#2117](https://github.com/orewyn/orewyn/issues/2117)).

## Decision

A block claim `held-use` of `orewyn:block/behaviour`. `hold-use` is asked for a click before `use-block` and answers the ticks to hold, `held-steps` runs in each tick with the block and side that the player looks at and answers the wear of the item, and `held-ends` closes it. orewyn keeps the hold, shows the use animation to others, casts the look and applies the wear.

## Consequences

- The client decides what it holds. An item that it does not hold in use sends a click every few ticks, so the hold starts again each time.
- A new hook and new exports break no plugin: only a plugin that claims `held-use` is asked. A component built with an older SDK has no such claim.
- A plugin that wears the item returns a number; it needs no inventory permission, and Unbreaking and `orewyn:player/damage-item` apply.
- A plugin does not choose the animation: the client draws that of the item.
