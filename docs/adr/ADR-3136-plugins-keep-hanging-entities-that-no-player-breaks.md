# ADR-3136. Plugins keep hanging entities that no player breaks

## Context

Plugins decide what a player breaks of a frame or a painting ([ADR-2869](ADR-2869-hanging-entities-break-as-in-vanilla.md)), but nothing cancels a dispenser's shot, a creeper's explosion or a lost support. A plugin that protects a build needs those too.

## Decision

`orewyn:world/break-entity` asks about what no online player caused. It has `target`, `cause` (`explosion`, `projectile` or `support`), `loss` (`all`, or `item` for a shot at a filled frame) and `cancel`. It is held back as an act of a player is ([ADR-0581](ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)).

- What vanilla forbids (`Fixed`, `Invulnerable`, `mob_griefing`) is checked before the event, and again when it is applied.
- A lost support is looked at again when the event is applied, so a frame that got a new block stays.
- A kept frame or painting without support is asked about again at its next look, 100 ticks later.
- What an online player caused raises `break-hanging` or `edit-stand` only. What a plugin or a command removes raises nothing.

## Consequences

- While a plugin watches it, such a break lands one tick later than in vanilla.
- A shot raises `projectile-hit` first. A plugin that cancels that event is not asked again.
- A plugin that keeps a frame without support is asked every 100 ticks for as long as it stays.
