# ADR-0384. Saved worlds record themselves in their folder

## Context

A plugin must create a world that is there after a restart, without writing the admin's config, and deleting a world cannot be undone.

## Decision

- A saved world is a folder `<namespace>/<name>` under `worlds.saved-folder`: an Anvil world and `orewyn-world.toml`, which holds its spawn point, generator and seed. There is no central list; the folders with a record are the saved worlds, read at the start.
- The calls are the contract `host:saved-worlds`, apart from `host:worlds/manage`. Creating, loading and copying need `host:saved-worlds/manage`; deleting needs `host:saved-worlds/delete`.
- Only a folder with a record is copied or deleted. A folder that is, holds or is inside the `path` of a world or template of the config is not listed, so no call can delete it.
- `worlds.max-saved` bounds how many the folder holds; a loaded one also counts toward `worlds.max`.
- Names do not nest.
- A world whose generator is not there does not load, because its new chunks would be saved empty for good.
- A saved world is an overworld stored as Anvil. Its blocks, block entities and the entities that chunks hold are kept; its time, weather, game rules and border are not.

## Consequences

The admin copies, backs up or removes a saved world as any vanilla world folder. Plugins share one namespace of saved worlds, so a plugin with the permission can load or delete another's. Files are handled on the tick thread, so a large copy makes a tick late.
