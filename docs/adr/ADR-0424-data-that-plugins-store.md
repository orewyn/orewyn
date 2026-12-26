# ADR-0424. Data that plugins store is saved with its owner

## Context

Plugin components live in memory, and the shared database does not follow a chunk or item that is reset, copied or deleted. Only the instance can save a value with its owner.

## Decision

- A key is `<plugin ID>/<name>`; the ID is everything before the last `/`. A value is a boolean, whole number, decimal number, text, bytes, list or group, kept as NBT.
- These values have no versions and no migration hooks, unlike components: a plugin that changes their shape reads the old one and writes the new one.
- A chunk and its blocks keep their values in the chunk model, saved in Anvil and Slime under the chunk key `orewyn:data`. Vanilla ignores the key and drops it when it saves the chunk. Polar has no place for them, and the converter reports the loss.
- A block loses its values when it becomes another block, whoever changed it, a piston included. A change of its state keeps them. A placed block takes no values from its item.
- `host:data/read` and `host:data/write` reach loaded chunks. A write applies after the calls of the tick, where ownership is checked again. A plugin changes its own keys, and another plugin's key only when its owner shared it; it never removes or shares it.
- A chunk or block holds at most 32 KiB, a chunk with its blocks 1 MiB, a value nests at most 64 lists and groups, and a plugin writes at most 4096 values and 4 MiB in a tick. A key has at most 256 bytes and an entry must be NBT with a value. The limits are checked before a write is queued and again when it is applied. The default grants nothing.
- An item keeps its values in `minecraft:custom_data` under `orewyn:data`, so they travel with it and take part in stacking. The SDK writes them; the host adds no call.

## Consequences

- Item values are not protected between plugins: a plugin that may write inventories may replace any item.
- An item from a client in creative mode does not get its `custom_data` back.
