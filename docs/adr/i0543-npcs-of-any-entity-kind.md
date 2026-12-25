# i0543. An NPC can be any kind of entity

Status: accepted

## Context

`host:npcs` made player NPCs only ([ADR 0485](0485-player-npcs.md)). Plugins also want a villager shopkeeper or a sheep that stands in a lobby, without the behaviour and saving of a spawned entity ([ADR i0194](i0194-plugin-entities.md)).

## Decision

- `host:npcs/write.look` sets the kind of an NPC and its look, as one binary NBT compound. It is a change like `equip`, kept when the number is spawned again, so `spawn` and `satchel::npc::Npc` stay as they are.
- Each call replaces the whole look. A new look is a new entity for those who see it.
- The host checks every key against the kind and turns it into an index of vanilla's entity data. A value that the kind does not have is refused by name.
- The NPC stays outside the entity store: it cannot walk, age, drop anything or take damage.
- `scale` is the `minecraft:scale` attribute of a living entity or player. Other kinds have no size but that of their own keys, such as `size` of a slime.
- A kind that is no player shows the name of the NPC as its custom name, ignores the skin, and hits name its kind.
- `ponytail:` the indices and names are copied from the 26.4.1 server jar, and a test holds the names to the vanilla data. Upgrade path: a report of `cargo xtask extract-data`.

## Security

1. Largest input: 16 KiB for one look, checked before it is read; the values of a display have the limits of `describe` ([ADR i0189](i0189-display-entity-data.md)).
2. A plugin pays for its own NPCs, at most 256.
3. Nothing waits for another side.
4. No panic path: every key and value is checked, with tests.
5. No new permission: `host:npcs/write` already puts entities in view.
6. Nothing secret or about a player is logged.

## Consequences

Poses and flags that a kind does not draw are accepted and do nothing. A new Minecraft version means reading the jar again.
