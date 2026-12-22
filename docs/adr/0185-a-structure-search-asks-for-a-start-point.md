# 0185. A structure search asks for a start point, and rules a column out by its climate

Status: accepted

## Context

`WorldStructures::nearest` is vanilla's `/locate` search: it walks the placement cells around a position, ring by ring, and stops at the first chunk where the wanted structure starts. The first version asked `start` of every candidate chunk. `start` builds the whole start, so each village candidate assembled a village, with a terrain height (`base_column`, about 1 ms) for every piece. The 51 recorded searches took 56 s, the worst 26 s; the vanilla server answered all of them in 3.6 s.

Vanilla does not build starts in a search either. `StructureCheck` asks `findValidGenerationPoint`: the generation point and the biome test, which for most types is one height.

Three facts make more possible than vanilla does:

- The set draws its structures in an order that depends on the seed and the chunk only, not on which of them can start.
- Nearly every candidate fails the biome test, and the test needs the height only for the Y of the biome.
- In the overworld only the depth, of the six climate values, changes with Y.

## Decision

- `WorldStructures::starts_with(set, structure, chunk)` answers what a search needs. It tries the wanted structure first, with `Detail::Point` (a jigsaw start stops after its first piece), and the structures drawn before it only when the wanted one can start. Its answer is that of `start(..)` compared with the structure; `the_cheap_check_matches_vanilla` holds it to the 2,407 recorded start attempts.
- Before a type asks for a height it asks `Context::may_allow`: can a biome of the structure be in this column at any Y that the point can end at? `BiomeSource::may_find` answers from one climate sample. The squared distance of an entry is a constant (its distance in the five other values and the offset) plus its squared depth distance. An entry whose depth interval holds the interval of another is at every depth no farther in depth, so when its constant is smaller it is nearer at every depth, and the other entry is never the nearest. A column is ruled out when every entry of the structure's biomes has such a rival of another biome. The comparison is strict, so ties, which vanilla decides by thread history, do not matter. `false` is certain; `true` falls through to the height and the exact test. Where another climate value depends on Y the probe looks at every quart of the column instead.
- `BiomeProbe` keeps one density evaluator for lookups in a row, and the tree is searched nearest child first with whole subtrees flagged as holding no entry of interest.
- Ring positions (strongholds) are moved to their biome when asked. A chunk asks only the seats within 7 chunks, the farthest the move goes, and a search moves the positions nearest seat first until no other seat can hold a nearer one. Each biome search starts with an empty search memory. Vanilla runs them on worker threads whose memory is left from other work, so no order is more vanilla than this one; the recorded positions of three seeds match.
- `base_column` uses the aquifer functions that the generator compiled, instead of compiling them for each column.

## Consequences

The 339 recorded searches take 2.1 s in all (the vanilla server: 33.9 s for them and one more), the worst 36 ms, and the first chunk of a worker with structures on 0.14 s instead of 3.0 s. A debug build checks every recorded search in the normal test run.

A search that passes the climate test still pays about 0.7 ms for a height: 0.5 ms for the density of the column and 0.2 ms for the aquifer's surface levels. Vanilla's height is cheaper, so searches with few candidates and several heights (abandoned camps, ruined portals) and stronghold searches, whose positions vanilla moves at world load, are slower than vanilla by up to 15 ms. The column cost is the terrain generator's to lower.

The filter relies on what `may_find` proves, not on the data: a data pack whose climate depends on Y, or whose biomes have nested depth intervals, gets the slower exact path or fewer columns ruled out, never a wrong answer.
