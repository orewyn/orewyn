# i0988. Data that plugins store on a world is saved in its own file of the dimension

Status: accepted

## Context

Issue [#988](https://github.com/orewyn/orewyn/issues/988), the second part of [#525](https://github.com/orewyn/orewyn/issues/525): a plugin attaches typed values to a world. A world has no chunk or item to carry them, as [ADR i0800](i0800-data-that-plugins-store.md) uses.

## Decision

- `host:data/read` gains `world` and `host:data/write` gains `set-world`, with the entries, keys, sharing and permissions of chunks and blocks. A world holds at most 32 KiB, and its writes count against the same limits of a plugin's tick.
- The values of a world in an Anvil save are `data.values` in `data/orewyn/plugin_data.dat` of its dimension, gzip NBT like the other saved files. Vanilla leaves the file alone. Two worlds of one save and different dimensions have their own values.
- They are read when the world loads and written on a save, a stop and every 6000 ticks while the instance autosaves, as the world border is. A file that cannot be read is logged and never written over.
- A temporary world, a `read-only` world, and a world with another storage or none, keeps its values until it unloads or the instance stops. A copy of a template starts without values, and a reset removes them.

## Consequences

The security questions ([standards](../design/security.md)): the new inputs are one function behind each of the two permissions, with the checks of ADR i0800. The new file is read from the world folder with the reader of the other saved files. There is no new listener or config key, and the default grants nothing.

A crash loses the changes since the last save. A replay starts without the values of a world. The converter does not carry the file to another format.
