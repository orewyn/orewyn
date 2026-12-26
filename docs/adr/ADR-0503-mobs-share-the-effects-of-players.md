# ADR-0503. Mobs share the status effects of players

## Context

Potions and tipped arrows must work on mobs as on players.

## Decision

- A mob that can be hurt keeps its effects with its wounds. The kernel builds the same `Living` for it as for a hit, so the rules of `kernel::combat` count effects down, heal, hurt and change damage for players and mobs alike. Damage of an effect goes through the stages of a hit.
- Health and the look of the effects are synchronised data.
- A saved entity keeps them as vanilla's `active_effects` and `AbsorptionAmount`.
- Speed and slowness change the walking speed that a mind drives a mob at, in `vanilla:physics`.
- No plugin hears of a change: the `effect-change` event names a player.

## Consequences

A mob gets effects only if it has health. The undead types are a list in the kernel.
