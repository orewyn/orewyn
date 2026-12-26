# 0191. The Polar storage

Status: accepted

## Context

The Polar milestone adds `polar:storage`. The reference implementation (hollow-cube/polar, commit `12568e87`, format version 8, MIT) is ahead of its `FORMAT.md`. The format has no chunk status, no light below or above the build height, no entities and no scheduled ticks. Its user data is free for the application that wrote it.

## Decision

- The reader and writer are our own code, written from `FORMAT.md` and the version rules of the reference reader. Versions 1 to 8 are read and 8 is written, with zstd. A newer version is refused with its number. The module keeps the reference's copyright notice.
- Only finished chunks are written. A partly generated chunk would read back as finished, so it is left out and generated again. The converter reports it.
- Chunk user data is kept in `Chunk::opaque` under `orewyn:polar_user_data`, so it survives a conversion through Anvil. World user data stays in a Polar world that the cluster runs; the converter copies chunks only, so it reports world user data as not carried over.
- A lit chunk gets dark light below the build height and open sky above it.
- Data of an older `DataVersion` goes to `orewyn:world-upgrade/api` as chunk NBT with the palettes and block entities. `vanilla:upgrade` passes data of 26.4 (5136) to 26.4.1 (5141) unchanged, because the block states of both are the same; the reference writes 5136.
- A whole-world storage gets every changed chunk in one save call, so that a save writes the file once.
- An unknown block state or biome refuses the file. The reference loads air or plains instead, which would lose the block at the next save.

## Consequences

A world from a later Minestom release is refused until the upgrader has fixers for it. A Polar world has no seed and no spawn point: the config or the generator gives them. Templates from Polar wait for the templates of the temporary worlds milestone.
