# 0410. Strongholds and mineshafts

Status: accepted

## Context

Vanilla's coded pieces keep state between the chunks that decorate them: whether a chest, a spawner or the spider spawner of a corridor is placed. Chests and fixed spawners have one position, so one chunk places them whatever the order. The spider spawner does not: each chunk that meets the corridor draws its own position, and the first decorated chunk wins. Loam's pieces must give the same blocks whichever chunk comes first ([ADR 0330](0330-one-piece-interface-for-all-structures.md)). A generated chunk also holds no entities, so the chest minecart of a mineshaft has nowhere to go.

## Decision

- Only the chunk that holds the middle of a corridor's first section may place its spider spawner. The other chunks draw as vanilla does before the spawner exists.
- The `hps`, `Chest` and `Mob` flags are saved as false. Vanilla reads them only while decorating, and a decorated chunk is not decorated again.
- A chest minecart places its rail and draws its loot seed, and spawns nothing.

## Consequences

Where vanilla decorated another chunk of the corridor first, the spider spawner is in another place, and the random draws after it in that chunk differ. Where the first section has no room in its chunk, Loam places no spawner there. Mineshafts have no chest minecarts until generated chunks hold entities.
