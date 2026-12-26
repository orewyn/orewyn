# ADR-0382. An NPC can be any kind of entity

## Context

Plugins want a villager shopkeeper or a sheep in a lobby, without the behaviour and saving of a spawned entity ([ADR-0265](ADR-0265-plugin-entities.md)).

## Decision

- `host:npcs/write.look` sets the kind of an NPC and its look, as one binary NBT compound of at most 16 KiB, checked before it is read. It is kept when the number is spawned again.
- Each call replaces the whole look. A new look is a new entity for those who see it.
- The host checks every key against the kind and turns it into an index of vanilla's entity data. A value that the kind does not have is refused by name. The values of a display have the limits of `describe` ([ADR-0261](ADR-0261-display-entity-data.md)).
- The NPC stays outside the entity store: it cannot walk, age, drop anything or take damage.
- `scale` is the `minecraft:scale` attribute of a living entity or player. Other kinds have no size but that of their own keys.
- A kind that is no player shows the name of the NPC as its custom name, ignores the skin, and hits name its kind.
- It needs `host:npcs/write`; a plugin has at most 256 NPCs. Nothing secret or about a player is logged.

## Consequences

Poses and flags that a kind does not draw are accepted and do nothing. `ponytail:` the indices and names are copied from the server jar, and a test holds the names to the vanilla data, so a new Minecraft version means reading the jar again; the upgrade path is a report of `cargo xtask extract-data`.
