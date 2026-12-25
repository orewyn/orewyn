# i1272. Mobs share the status effects of players

Status: accepted

## Context

Splash and lingering potions and tipped arrows worked on players only ([issue 1272](https://github.com/orewyn/orewyn/issues/1272)). Witches, conduits and curing need effects on mobs.

## Decision

A mob that can be hurt keeps its effects with its wounds. The kernel builds the same `Living` for it as for a hit, so the rules of `kernel::combat` count the effects down, heal, hurt and change the damage for players and mobs alike. Damage of an effect goes through the stages of a hit. The mob's health and the look of its effects are synchronised data, which tracking sends like any other value. A saved entity keeps them as vanilla's `active_effects` and `AbsorptionAmount`. Speed and slowness also change the walking speed that a mind drives a mob at, in `vanilla:physics`.

No plugin hears of a change: the `effect-change` event names a player.

## Consequences

A mob gets effects as soon as it has health. The undead types are a list in the kernel until an entity type tag reaches it.
