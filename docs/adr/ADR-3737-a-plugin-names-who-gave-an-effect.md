# ADR-3737. A plugin names who gave an effect

## Context

The advancement trigger `effects_changed` can ask which entity gave a status effect. Vanilla behaviour that gives such an effect belongs to plugins, and `add-effect` names nobody.

## Decision

`host:players/change.add-effect-from` gives an effect with the UUID of a player or mob. The instance keeps that entity's type with the change, also while plugins are asked about it, and tells the advancements of it at once. Every other change of an effect has no source.

## Consequences

Only the type of the source reaches a condition. An effect of a potion, an arrow or a beacon has no source. Other plugins cannot read the source from `orewyn:player/effect-change`.
