# i0800. Data that plugins store is saved with its owner

Status: accepted

## Context

Issue [#525](https://github.com/orewyn/orewyn/issues/525) asks that a plugin attaches typed values to items, players, entities, chunks, blocks and worlds, saved with their owner. Plugin components live in memory, and the shared database does not follow a chunk that is reset, copied or deleted. Only the instance can save a value with its owner. This is the first part ([#800](https://github.com/orewyn/orewyn/issues/800)): items, chunks and blocks.

## Decision

- A key is `<plugin ID>/<name>`; the ID is everything before the last `/`. A value is a boolean, a whole number, a decimal number, a text, bytes, a list or a group, kept as NBT.
- These values have no versions and no migration hooks, unlike components: a plugin that changes their shape reads the old one and writes the new one. A component row is memory of a running plugin; these are saved data of a chunk or an item.
- A chunk and its blocks keep their values in the chunk model, saved in Anvil and Slime under the chunk key `orewyn:data`. Vanilla ignores the key and drops it when it saves the chunk; its own data is untouched. Polar has no place for them and the converter reports the loss.
- A block loses its values when it becomes another block, whoever changed it, a piston included. A change of its state keeps them. A placed block takes no values from its item.
- `host:data/read` and `host:data/write` reach loaded chunks. A write applies after the calls of the tick, where ownership is checked again. A plugin changes its own keys, and another plugin's key only when its owner shared it; it never removes or shares it.
- A chunk or a block holds at most 32 KiB, a chunk with its blocks 1 MiB, a value nests at most 64 lists and groups, and a plugin writes at most 4096 values and 4 MiB in a tick.
- An item keeps its values in `minecraft:custom_data` under `orewyn:data`, so they travel with it and take part in stacking. The SDK writes them; the host adds no call. They are not protected between plugins: a plugin that may write inventories may replace any item.

## Consequences

The security questions ([standards](../design/security.md)): the new inputs are two host imports behind two permissions. A key has at most 256 bytes, an entry must be NBT with a value, and the limits above are checked before the write is queued and again when it is applied. Values are read from the world folder by the chunk reader, with its limits. There is no new listener, file reader or config key, and the default grants nothing.

Players followed in [ADR i1010](i1010-data-that-plugins-store-on-players.md) and worlds in [ADR i0988](i0988-data-that-a-world-stores.md). Entities of plugins followed in [ADR i1034](i1034-data-that-plugins-store-on-entities.md). A world storage plugin does not receive the values, because the chunk bytes of `orewyn:world-storage` have no field for them, so it loses them. An item from a client in creative mode does not get its `custom_data` back. A test opens a world with values in the vanilla server and reads it again (`plugins::data::vanilla`); it runs when `OREWYN_VANILLA_JAVA` names a Java for the server.
