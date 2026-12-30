# ADR-3379. Plugins save the dying, and a plugin replaces the core's totem

## Context

Fallow owns the totem of undying ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)). Its plugin needs more from a cancelled death than full health ([ADR-0436](ADR-0436-plugins-decide-death-and-respawn.md)), and the core's totem ([ADR-0488](ADR-0488-the-totem-of-undying.md)) must not answer beside it.

## Decision

- `orewyn:player/death` and `orewyn:world/entity-death` say whether the damage bypasses invulnerability and which item each hand holds.
- A plugin that cancels either sets `health`, the health that is left, and `totem`, the item of the totem animation.
- The client takes the item of its animation from its main hand if that has `death_protection`, so the held slot shows the named item with that component for the length of the animation. Others see the particles and hear the totem.
- A plugin with `replaces = ["vanilla:totem"]` in its manifest turns off the core's totem while it runs. It needs `host:players/change`. `vanilla:totem` is also a part that `[plugins]` turns off ([ADR-0555](ADR-0555-each-part-of-survival-has-a-switch.md)).

## Consequences

- A decide handler does nothing but decide, and a cancelled event reaches no react handler. A plugin takes the item and gives effects in its tick system, one tick later.
- `vanilla:totem` is the only part that a manifest can replace.
