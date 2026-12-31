# ADR-3506: A plugin shears gear off a mob

## Context

What shears take off a mob is vanilla behaviour, which a plugin provides. A click on a mob that wears nothing to shear must still do what it did, so the plugin has to know what the mob wears before it answers the click. The mind of a mob that lists a click takes every such click, worn or not.

## Decision

The plugin answers `orewyn:player/interact-entity` and cancels it only when there is gear to take. `mobs_near` says what each mob holds and wears, `equip_any` reaches the body and saddle slots, and `raise_player_sheared_equipment` tells the advancements. The instance gets no rule of its own.

## Consequences

The gear that a plugin reads is that of the last tick. A criterion sees only the type of the mob. A plugin that reads the mobs near a point has to be built again, as their rows carry the gear.
