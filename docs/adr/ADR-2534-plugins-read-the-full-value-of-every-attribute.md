# ADR-2534. Plugins read the full value of every attribute

## Context

A plugin could read only the base value and the plugin modifiers of eight attributes, so it could not do vanilla's `attribute ... get` ([#2534](https://github.com/orewyn/orewyn/issues/2534), [ADR-0784](ADR-0784-plugins-read-the-attributes-of-any-entity.md)).

## Decision

- The instance has a table of the 40 attributes of the `attribute` registry, with the base of a player, the default, the range and whether vanilla tells clients of it.
- `host:players/state` and `host:entities/any` have `attribute-value`, which only reads. It answers from what the last tick published: the base, then the modifiers of items, enchantments, effects, sprinting, creative mode and plugins, one for each ID, held within the range.
- `set-attribute` and the modifiers accept every attribute of the table.
- What a type of mob has beyond its health, speed and jump, such as the attack damage of a zombie, is vanilla behaviour of the mobs' provider, so the instance starts from the default.
- An update of a client's attribute that a plugin set or modified holds what items add too, as an update replaces all that the client has.

## Consequences

- The server heeds a plugin's base where it did before. For the other attributes, the value is held, read back and, where vanilla does, told to the client.
- The damage and armour of combat still come from the instance's own tables, not from the value.
- Powder snow adds no modifier: the instance does not freeze players.
- A player or mob that appeared in this tick cannot be read until the next.
