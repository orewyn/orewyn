# i1544. A plugin runs hunger through the exertion of players

Status: accepted

## Context

[Issue 1544](https://github.com/orewyn/orewyn/issues/1544) asks that a plugin decides how fast players get hungry, what food gives and what an empty food bar does ([ADR i1525](i1525-orewyn-is-only-the-core.md)). A plugin already sets food, saturation and health and hears of eating. It did not hear what costs food, and could not hurt a player with a damage type.

## Decision

- `orewyn:player/exertion` is a reaction with one event for each player and tick. It holds the exhaustion that vanilla charges, by cause: jumping, sprinting, swimming, mining, attacking, being hurt, lunging and status effects. The kernel already works these amounts out, and one unit for all causes lets a plugin scale or drop a cause without copying vanilla's table. Amounts are kept only while a plugin listens.
- `host:players/change.damage` hurts a player by a damage type, through the damage stages and `orewyn:player/damage`. Starving is `starve`.
- Healing is `set-vitals` with `health`, which exists.
- The native hunger stays until a plugin passes the same recordings. An admin turns it off with the switch of [issue 1526](https://github.com/orewyn/orewyn/issues/1526) to let a plugin run it.

## Consequences

- The security questions ([standards](../design/security.md)): no new packet, listener or config key. The new host import is behind the permission `host:players/change`, refuses an amount outside 0 to 1024, and an unknown damage type hurts nobody. The event has a fixed size and at most one for each player and tick.
