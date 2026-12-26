# ADR-0568. A plugin runs hunger through the exertion of players

## Context

A plugin that runs hunger ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)) has to hear what costs food and to hurt a player with a damage type.

## Decision

- `orewyn:player/exertion` is a reaction with one event for each player and tick. It holds the exhaustion that vanilla charges, by cause: jumping, sprinting, swimming, mining, attacking, being hurt, lunging and status effects. Amounts are kept only while a plugin listens.
- `host:players/change.damage` hurts a player by a damage type, through the damage stages and `orewyn:player/damage`. Starving is `starve`. It needs the permission `host:players/change`, refuses an amount outside 0 to 1024, and an unknown damage type hurts nobody.
- Healing is `set-vitals` with `health`.
- The native hunger stays until a plugin passes the same recordings. An admin turns it off with its switch ([ADR-0555](ADR-0555-each-part-of-survival-has-a-switch.md)) to let a plugin run it.
