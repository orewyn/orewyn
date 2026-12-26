# ADR-0440. Data that plugins store on a world is saved in its own file of the dimension

## Context

A world has no chunk or item to carry plugin values ([ADR-0424](ADR-0424-data-that-plugins-store.md)).

## Decision

- `host:data/read` has `world` and `host:data/write` has `set-world`, with the entries, keys, sharing and permissions of chunks and blocks. A world holds at most 32 KiB, and its writes count against the same limits of a plugin's tick. The default grants nothing.
- The values of a world in an Anvil save are `data.values` in `data/orewyn/plugin_data.dat` of its dimension, gzip NBT. Vanilla leaves the file alone. Two worlds of one save and different dimensions have their own values.
- They are read when the world loads and written on a save, a stop and every 6000 ticks while the instance autosaves. A file that cannot be read is logged and never written over.
- A temporary world, a `read-only` world, and a world with another storage or none keep their values until the world unloads or the instance stops. A copy of a template starts without values, and a reset removes them.

## Consequences

- A crash loses the changes since the last save.
- A replay starts without the values of a world, and the converter does not carry the file to another format.
