# 0121. The world spawn is a climate search, then a walk over generated chunks

Status: accepted

## Context

In 26.4.1 the world spawn has two stages. `NoiseBasedChunkGenerator.getOrigin` runs `NoiseSpawnFinder` over the `spawn_target` points of the noise settings: it scores block positions by how far their climate (continentalness, erosion, ridges, temperature, vegetation) is from the target intervals, plus a distance penalty, in three passes (the origin, rings up to 2048 blocks apart by 512, rings up to 512 apart by 32). Then `MinecraftServer.setInitialSpawn` walks a square spiral of chunks around that origin chunk and takes the first column that `PlayerSpawnFinder.getLevelRespawnPos` accepts, reading heightmaps and blocks.

## Decision

- The climate search matches vanilla exactly, on the point path of the density functions, and compared with the server for seven seeds. Its trigonometry uses fdlibm `sin` and `cos`, which agree with `Math.sin` and `Math.cos` for these arguments.
- The chunk walk is built over a `SpawnColumns` trait (heightmaps, fluid check, full top face). `orewyn-vanilla-gen` does not generate chunks, so the kernel implements the trait over the chunks it has. The walk is unit tested on synthetic columns; its end to end check belongs with the reference chunks.

## Consequences

- The `spawn` function of `orewyn:world-gen/api` combines both: it needs the chunks around the origin at `full` status for a finished answer, which the kernel already loads for the spawn area.
