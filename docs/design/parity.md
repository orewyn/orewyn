# Parity tiers

The default is Tier 1: the vanilla experience, with nothing broken. Each first-party plugin declares its tier. The default config loads Tier 1 plugins only.

| Tier | Definition | Examples | Default |
|---|---|---|---|
| 1. Vanilla | Same behaviour as the vanilla server, including update order, timings and known quirks such as quasi-connectivity | Parity-mode redstone, vanilla mobs, vanilla world generation | Yes |
| 2. Vanilla-compatible | Same results in normal play. Timing or order can differ. | Performance-mode redstone, one-tick delay at region borders, sharding | No. The admin must enable it. |
| 3. Custom | Deliberate changes to vanilla behaviour | Minigame rules, older combat styles | No |

Rules:

- The behaviour test suite verifies Tier 1. Each test sets inputs (seed, player actions, ticks) and checks the result against the expected vanilla behaviour. The tests encode vanilla behaviour. The vanilla server is not a dependency. Redstone circuits are cases with recorded vanilla results ([redstone](redstone.md)).
- Tier 1 world generation gives the same blocks as vanilla for the same seed. Terrain comes from a generator plugin such as `fallow:world-gen`, whose tests carry that proof. The core tests use reference chunks recorded from vanilla. These are vanilla data and go in `data/vanilla/`.
- A Tier 1 failure blocks a release.
- Regions that tick in parallel keep Tier 1: they merge before an interaction can cross a border. A one-tick border delay is Tier 2.
- A plugin that declares Tier 1 and fails the suite cannot ship as Tier 1.

## Success metrics (proposed)

The first user is the author's survival server. The metrics measure that server first, then the open-source project.

| Metric | Target for the stable release |
|---|---|
| Tier 1 behaviour tests that pass | 100% at each release |
| World generation chunks that match vanilla for the same seed | 100% of sampled chunks |
| Tick time on the author's server at peak | 20 TPS, 99th percentile under 50 ms |
| CPU and memory against Paper, same hardware and world | Lower than Paper on both |
| Automated test suites on the release build | All pass, with no timed soak run |
| Open Tier 1 issues reported by players | 0 at release |
| Hot reload | No missed tick |
| Time for a new developer to make a first plugin with the Rust SDK | Under 1 hour |
| External contributors and published third-party plugins | Measured. No target in the stable release. |

## Reference chunks

World generation is checked against chunks that the vanilla server wrote. `cargo xtask reference-chunks --accept-eula` records them into `data/vanilla/<version>/reference/<set>/<seed>/` ([guide](../guides/reference-chunks.md), [ADR-0088](../adr/ADR-0088-the-reference-chunk-recorder.md)). Nothing it writes is committed.

- Three sets. `terrain` runs vanilla with a generated data pack that empties every biome's feature list (carvers stay), so terrain, surface and carvers can be checked before features exist. `features` runs the vanilla data. Both use `generate-structures=false`, so terrain near structures matches without the beardifier. The `structures` set runs the vanilla data with `generate-structures=true`, in each dimension (`--dimension nether` or `end`); `cargo test -p orewyn --test it anvil_structure_parity --release` compares the structure starts, the references and the saved pieces of its chunks (jigsaw, stronghold, mineshaft, fortress, nether fossil and the ocean structures), `anvil_structure_blocks_parity` compares the blocks and block entities inside the pieces of villages, pillager outposts, ancient cities, trail ruins, trial chambers, abandoned camps, strongholds, mineshafts, Nether fortresses, bastion remnants and nether fossils, woodland mansions, end cities and the ocean structures, and, in the overworld, of the blocks only those that terrain adaptation changes (`structure_terrain_parity`). The starts of the Nether and the End are also checked in every test run against `reference/structure_dims.txt`, which holds each start's generation point. The `nearest` lookup is checked against 340 `/locate` answers of a vanilla server in `reference/locate.txt`: 34 structures from 10 positions, in a world with no chunk generated. One of them showed that a mineshaft tests its biome at the middle block of its chunk (`getMiddleBlockX`), one block east of where orewyn tested: the two are in different biome quarts, which none of the 2,407 recorded start attempts told apart.
- Fixed seeds and chunks. At least three seeds. For each: the 32 by 32 chunks around the world spawn, and 64 chunks spread up to 100,000 blocks away. The positions come from a fixed sequence, so every machine records the same chunks.
- The End's dragon fight. The recorder has no player, so the fight builds nothing and no End chunk is skipped for it ([ADR-0564](../adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)).
- Light. The `light` chunks are the `features` chunks with the light that vanilla computes again from their final blocks, which `vanilla:lighting` is compared with ([light parity](../guides/reference-chunks.md#the-light-parity-check)).
- Two load orders. Vanilla's output for some chunks depends on the order in which neighbours loaded. The recorder generates each set twice on a fresh world, once in the planned order and once in the reverse, and lists the target chunks that differ in `manifest.json` (`order_dependent`). The terrain check skips them and says how many it skipped. A run fails if a server ran out of memory or exited badly ([ADR-0224](../adr/ADR-0224-the-recorder-refuses-a-failed-server.md)).
- The decoration order. A Java agent writes the order in which the first run decorated its chunks into `order.txt`, and the features check replays it, so it compares every target chunk ([ADR-0564](../adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)). Parity means: given the order that vanilla used, orewyn writes the same blocks. The served world may use any other legal order, as vanilla does.
- Blending. `cargo xtask reference-upgrades` also records the chunks that the current server generates around an upgraded world, without features and structures, and `anvil_blending_parity` compares every block and biome of them, the terrain that half-made old chunks keep, and the saved surface heights ([reference upgrades](../guides/reference-chunks.md#reference-upgrades)).
- A missing recording. `cargo test` skips a test that compares with a recording and says so. With `OREWYN_PARITY_REQUIRE=1`, which the full `cargo xtask check` sets (not `--changed`), it fails and names the command that records it.
- The reference is a vanilla world folder (`level.dat`, `data/`, `dimensions/minecraft/overworld/region/`), so `orewyn::storage::anvil` opens it like any world.

## Java-exact maths and ground truth

`orewyn::vanilla::worldgen` copies Java's arithmetic: wrapping integers, `f32` where vanilla uses floats, fdlibm for `StrictMath`. Each ported routine is tested against values printed by the vanilla server's own classes, using the small Java programs in `crates/orewyn/reference/` ([ADR-0082](../adr/ADR-0082-the-vanilla-generator-crate-and-java-exact-maths.md)). Known gap: `Math.log` on HotSpot differs from `StrictMath.log` in the last bit for some inputs, which can touch gaussians only.
