# ADR-0811. Claimed blocks hear of the steps and falls on them

## Context

Turtle eggs break when a player or a mob steps or lands on them. `orewyn:player/step-on-block` names players only, and no block hook heard of a mob ([ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md)).

## Decision

- Two more pairs can be claimed: `step-on` and `fall-on`, as vanilla's `stepOn` and `fallOn`. They give who it is, as a hit names its target, and for a step whether a player sneaks, for a fall how far it was.
- `step-on` comes in each tick that a player or a mob is on the block. The instance rolls no chance and skips no sneaking player: the plugin decides.
- Each comes in one call for each world, plugin and tick, as the other hooks do.
- The instance changes nothing by itself. The plugin breaks or changes the block.

## Consequences

- A claimed `step-on` costs one entry for each player and mob on such a block in each tick.
- Only the block 0.2 below the feet hears of it, so an entity on the edge of a claimed block is not heard of.
- A fall that does no harm because the player may fly, or ends in water, is no fall for `fall-on`.
- Only players and mobs: items, carts and arrows are not heard of.
