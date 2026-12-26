# ADR-0645. Plugins name where damage comes from

## Context

Vanilla's `damage ... at` and `damage ... by ... from` decide the knockback and the death message, and `host:entities/any.damage` names neither.

## Decision

- `host:entities/any` gets `damage-at`, with a point, and `damage-by`, with the entity that touches the victim and the entity that caused it, both named by UUID. The SDK has `damage_any_at` and `damage_any_by`.
- The hit takes the path of the game, with the same events. A player who caused it is its attacker, so `pvp` can forbid it and the kill is theirs. A mob that caused it makes the difficulty scale it.
- Enchantments of the attacker and of the victim's armour, such as fire aspect and thorns, do not answer it, as they do not answer vanilla's command.
- A shot thing that flies, given as `by`, pushes along its flight, as vanilla does.
- A causer counts as a mob, for the difficulty and the statistics, only when it is a living entity.
- A killer that is removed before the death is carried out is not named: the message is that of `generic`.
- A hit whose entity is gone by the end of the tick does nothing.

## Consequences

- The two calls are on [`host:entities/any`](ADR-0642-plugins-act-on-any-entity.md), so a plugin that damages a player with a source needs its permission.
- `orewyn:player/damage`, `orewyn:world/entity-damage` and `orewyn:player/death` name a player as attacker or killer, not a mob.
- A named mob is written by its plain words in the death message, as for a bite.
