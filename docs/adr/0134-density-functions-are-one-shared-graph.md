# 0134. Density functions are one shared graph with column caches

Status: accepted

## Context

A chunk of `vanilla:overworld` cost about 330 ms of one core, against about 6 ms for the vanilla fill. The density functions were a tree: a function that many others name (`continents`, `offset`, a shift noise) was a copy in each of them, a spline sampled each of its coordinates once for each place it appears, and nothing remembered that most climate functions do not depend on Y.

## Decision

- **One flat array.** `compile_all` compiles several functions into one `Graph`: a `Vec` of operators whose children are indices. Equal operators are stored once. The generator compiles the eight router functions it uses into one graph, and the six aquifer functions into another, once for each generator.
- **Caches by evaluation.** The volume path computes a node once for each volume it is asked for. The point path keeps the value of each node at its last position, and stays lazy: a branch that is not taken is not computed.
- **Column caches.** A node is marked Y-free when no input of it can depend on Y. The volume path computes it over one layer and repeats it up the columns; the point path keys it by X and Z only. This is what vanilla's 2D caches do. `upscale` and `find_top_surface` are never Y-free, because `upscale` rounds by the shape of its volume.
- **Vanilla's `cache` operator stays a pass-through.** The graph caches every node, so it needs no marker.
- **Biome search.** `BiomeSource::find_near` starts from the previous answer as an upper bound only, so it prunes more and returns what a search with an empty memory returns.
- **Read once.** `WorldgenData` keeps the JSON it has read, and the aquifer functions are no longer compiled for each chunk.

## Consequences

- A function is not a tree that can be walked: a new operator needs a `Node`, its Y-free rule, and an arm in both evaluators.
- A wrong Y-free rule would change terrain. `density/graph_tests.rs` checks the shared and column paths against single points, and the parity check compares every block with vanilla.
- A chunk went from about 290 ms to about 40 ms of one core, with the same blocks in all 2,872 reference chunks of three seeds. It is still slower than vanilla's (see [performance](../design/performance.md)). What remains is spread over the biome search, the block biomes, the material rules and noise, not over repeated density work.
