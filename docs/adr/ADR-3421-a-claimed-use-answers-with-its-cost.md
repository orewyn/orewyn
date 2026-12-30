# ADR-3421. A claimed use answers with its cost

## Context

`use-block` of [ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md) answered only yes or no, so nothing wore and no use was counted unless each plugin wrote creative mode and Unbreaking again. A block such as a candle cake also answers by where it is clicked.

## Decision

`use-block` and `hold-use` get the cursor. `use-block` answers with an optional `item-cost`, the type that `dispense` already answers with (renamed from `dispense-cost`), and the core pays it as for its own uses.

## Consequences

The signatures break: a plugin with `use_block` returns `Option<ItemCost>` instead of `bool`. A cost raises no `orewyn:player/use-bucket` or `ignite`, because the plugin has already changed the blocks when it answers.
