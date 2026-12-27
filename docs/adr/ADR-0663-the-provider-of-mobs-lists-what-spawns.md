# ADR-0663. The provider of a world's mobs lists what spawns

## Context

The mobs of a world can be a plugin's ([ADR-0593](ADR-0593-a-plugin-runs-the-mobs-of-a-world.md)), but the spawn cycle still read the lists of the vanilla data. The copy of the vanilla mobs cannot leave the core while the core also decides which of them appear.

## Decision

- `orewyn:mobs/api` has `spawns`, asked once at load: a list of `SpawnList`, each for a biome, a biome tag or a structure, and one category.
- In a world whose mobs are a plugin's, the spawn cycle reads these lists instead of the data's, also when they are empty. A world with `vanilla:mobs`, or with no mobs, keeps the data's lists.
- The core keeps the rest of the cycle: caps, spawn costs, the chance of herds in a new chunk, the placement rules of each type, how far a structure reaches, and despawning. The spawn rules of plugins' own mobs still join the lists.
- The `vanilla:mobs` switch turns off the data's lists, not a provider's.

## Consequences

- Every provider must answer `spawns`. A provider that answers no list has a world where nothing spawns by itself.
- A provider cannot keep the data's lists and add to them; it states what it wants.
