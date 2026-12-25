# i0578. A hit wears gear through `damage-item`, and health is saved as vanilla's `Health`

Status: accepted

## Context

[ADR i0196](i0196-melee-damage-is-a-kernel-pipeline-with-stage-events.md) left three things out of melee: shields did not wear, armour did not wear, and a player's health was forgotten at a leave.

## Decision

- A hit wears gear when it lands, after `orewyn:player/damage` decided it. The shield loses vanilla's cost of what it blocked. Each armour piece loses a quarter of the damage that reaches it, at least 1. Netherite takes none from fire. A piece that returns thorns loses 2.
- All of it goes through the durability path of every other tool, so Unbreaking applies and a plugin can cancel it with `orewyn:player/damage-item`.
- Health is kept in the player file under vanilla's key `Health`. A player who leaves while dead is saved with no health and respawns when it joins ([ADR i0904](i0904-a-player-who-leaves-dead-respawns-at-the-join.md)).

## Consequences

- One hit on a full suit can raise five `damage-item` events.
- The weapon of the attacker still does not wear.
