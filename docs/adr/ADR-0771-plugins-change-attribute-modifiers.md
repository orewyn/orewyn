# ADR-0771. Plugins change attribute modifiers

## Context

A plugin could set the base value of an attribute, which one plugin at a time can hold. Vanilla's `attribute ... modifier` lets several changes stack, each with an ID, and take one off again without knowing the others ([#1732](https://github.com/orewyn/orewyn/issues/1732)).

## Decision

- `host:players/change` and `host:entities/any` have `add-attribute-modifier` and `remove-attribute-modifier`; `host:players/state` has `attribute-modifiers`. A modifier is an ID, an amount and one of vanilla's three operations.
- They reach the attributes that `set-attribute` reaches ([ADR-0340](ADR-0340-plugins-change-the-player-s-body.md), [ADR-0642](ADR-0642-plugins-act-on-any-entity.md)), under the same permissions.
- Adding an ID that the attribute has replaces that modifier. A call applies later and returns nothing, so it cannot fail for an ID that is taken, as vanilla's command does.
- A modifier lasts as a base value does: not saved, kept through a death, gone when the player leaves or the entity unloads. A plugin adds it again at join.
- The instance counts `max_health` with the modifiers, and a mob also `jump_strength` and `step_height`. The client of a player is told the base and every modifier and does the rest.
- An attribute keeps 64 modifiers of plugins at most; a new one past that is dropped.

## Consequences

- Modifiers of items and effects are not listed by `attribute-modifiers`.
- The modifiers of a mob or of another player cannot be read through `host:entities/any`, as their base values cannot: [#2492](https://github.com/orewyn/orewyn/issues/2492).
