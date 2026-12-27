# ADR-0721. Plugins read and change data as NBT by path

## Context

`/data`, `execute if data` and `execute store` read and change the NBT of block entities, entities, players and command storage. A plugin had block entities only. The kernel keeps entities and players as typed state, not as NBT, and command storage did not exist.

## Decision

- `host:nbt/read` and `host:nbt/write` take a target, an entity or online player by UUID or a command storage by ID, and a vanilla NBT path. They have permissions of their own.
- A read is a queued call with a ticket, answered at `#[orewyn::data_read]` with every match. Publishing the NBT of every entity each tick would cost far more than the reads are worth.
- A change applies after the plugin calls of the tick, in order, on the data as it is then. One that cannot apply is logged and dropped.
- The NBT of an entity is what a chunk would save. A change is read back as a loaded entity and put onto the live one, which keeps its ID, type, UUID and riders.
- The NBT of a player is its player file with what the running world knows. A change is written to the file, and what it changed is given to the live player. Vanilla refuses to change a player; a plugin may, because a plugin has no other way to keep vanilla keys that orewyn does not know.
- Keys that start `orewyn` are not shown and cannot be changed: they hold what other plugins stored.
- Command storage is vanilla's `data/<namespace>/command_storage.dat` in the default world, saved with the other data.

## Consequences

- A key that orewyn does not run is kept and saved, and changes nothing in the game. Vanilla drops such a key.
- A change to a player's recipe book, statistics or last death does not reach the live player, and the next save writes them over.
- An entity that the kernel does not run, such as a placed armour stand, a minecart or a boat, is not reached.
- Command storage is per instance; instances of a cluster do not share it.
