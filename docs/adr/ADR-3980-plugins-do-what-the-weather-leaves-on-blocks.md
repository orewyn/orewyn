# ADR-3980. Plugins do what the weather leaves on blocks

## Context

In cold or wet weather, vanilla turns water to ice, piles up snow and fills cauldrons. [ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md) gives survival behaviour to Fallow and does not name these three. No block claim fits them, because snow falls on any block.

## Decision

- Ice, snow layers and cauldrons filled by rain or snow are a plugin's. Fallow brings them.
- The core keeps the weather as a value, where rain and snow fall, and what rain does to fire and to burning bodies.
- The core gives the weather ticks as a claim that one plugin holds for whole worlds. It picks the columns and hands the plugin those of one world and tick in one call, each with its first free block above the ground and what falls there. Dry columns come too, because water freezes without rain.
- While a plugin holds the claim, the core changes no block by the weather. If the plugin fails, the claim holds, as for [projectile hits](ADR-3406-plugins-claim-projectile-hits.md).
- The native code stays, with fixes for its bugs, until Fallow runs the same. Then it is removed. It gets no switch of its own, because the claim turns it off.

## Consequences

- Until the claim exists, nothing turns the native code off.
- Once the native code has left, water does not freeze, snow does not pile up and cauldrons do not fill by the weather on an instance without plugins.
