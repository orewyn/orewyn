# ADR-2594. The damage event names the mob that hurt a player

## Context

A pet fights what hurts its owner, but `orewyn:player/damage` named an attacker only when a player did it ([ADR-0497](ADR-0497-the-kernel-keeps-a-mobs-anger.md)), and `MobSense::hurt_by` is for mobs only.

## Decision

- `orewyn:player/damage` carries `attacker-mob`, the entity that did it when a player is hurt and no player did it. It bit, hit or shot them.
- It is the `target-entity` of the `attack` event, so a plugin gets its type, its owner and its UUID, which is the ID that the mind of a mob knows it by.
- `attacker` stays a player. `orewyn:world/entity-damage` does not name a mob, as a mind already hears `hurt_by`.
- The mind of a mob is told nothing more. The plugin keeps what it heard.

This replaces the last point of the decision of ADR-0497.

## Consequences

The record of the event changes, so plugins are built again. A shooter that is gone when the blow lands is not named.
