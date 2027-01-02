# Milestone: nether

This is the prompt for the Nether milestone. It follows the roadmap entry "Nether". A hotbed is a bed of soil warmed from below: the Nether is the world that burns under the overworld.

Status: built; closed on 2026-12-23. Terrain, features and light match vanilla on all recorded Nether chunks. The real client has joined it ([orewyn/fallow#400](https://github.com/orewyn/fallow/issues/400)).

---

You are a senior Rust engineer. You build the Nether milestone of Orewyn, on top of the overworld milestone. Read `AGENTS.md`, `docs/design/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: an admin adds a Nether world with one config table, and a vanilla client sees the same Nether that the vanilla server makes for the same seed, block for block, biome for biome and light level for light level, except structures. The Nether is vanilla data on the machinery of the overworld milestone: the new code is what the overworld does not need.

Project context:

- The overworld milestone built the chunk model, the generation, storage and lighting contracts, `vanilla:overworld` (terrain and features), `vanilla:anvil`, `vanilla:lighting`, the reference chunk recorder and the parity check. The world config accepts only `minecraft:overworld` as the dimension type.
- Vanilla generates the Nether from the same density-function machinery with other noise settings (`minecraft:nether`), a multi-noise biome source with the Nether preset, a lava sea, no aquifers and no ore veins, its own surface rules, carvers and features. The dimension type has no sky light, a ceiling, a height of 0 to 256 and fixed ambient light.

## Can start

- After track B of the overworld milestone (the density functions, the noise router and the multi-noise biome source) and track D (lighting). It does not need track E to be finished: Nether terrain work runs in parallel with overworld features. Nether features need the feature pipeline from track E step 1.
- It touches `crates/orewyn/src/vanilla` (new modules), `crates/orewyn/src/vanilla` (no sky light), `crates/orewyn/src/config` (the dimension type) and the edge's join and respawn packets.

## Scope

In scope:

- The `type` world key accepts `minecraft:the_nether`. The edge sends the matching dimension type in the join and `respawn` packets.
- The dimension type's height, logical height, ceiling, ambient light and "has sky light", read from the vanilla data, in the chunk model and the light engine.
- `vanilla:nether`: a generator ID in the same crate as `vanilla:overworld`, with the Nether noise settings, biome source, surface rules, carvers and features. The two IDs share one parent, `vanilla:worldgen`, so an admin can turn either off.
- Lighting without sky light.
- Anvil: the Nether's folder in a vanilla world, so `path` can point at a vanilla save and open its Nether.
- Reference chunks for the Nether: `terrain` and `features` sets, and the parity check for them.

Out of scope:

- Nether structures: fortresses, bastions, ruined portals (the structures milestone).
- Nether portals: lighting them, travel between worlds, the 8 to 1 coordinate scale, portal search and creation. They need block interaction (the breaking and placing milestone) and a portal contract. `ponytail:` a plugin moves a player between the overworld and the Nether with `host:worlds/manage`, as between any two worlds.
- Nether mobs (the Nether mobs milestone). Lava flow (the fluids and portals milestone).

## World config

```toml
[worlds."orewyn:world_nether"]
type      = "minecraft:the_nether"
generator = "vanilla:nether"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
path      = "worlds/world"            # the same save as the overworld, as in vanilla
seed      = "orewyn"
```

- Two Orewyn worlds can share a vanilla save folder when their dimension types differ; `vanilla:anvil` picks the dimension's folder. Two worlds with the same `path` and the same type stop the start.
- A generator that does not support a world's dimension type stops the start, with the world, the generator and the types it supports. `orewyn:world-gen/api` gains `dimension-types() -> list<string>`; `example:flat` supports all of them.
- The default config stays one overworld. The guide shows how to add the Nether.

## Generation

- Noise settings `minecraft:nether`: no aquifers, the lava sea at the vanilla sea level, the default fluid, and the settings that differ from the overworld. The noise code of the overworld milestone takes all of these from the data; anything that is hard-coded for the overworld moves into the data path, with a test.
- The multi-noise biome source with the Nether preset (crimson forest, warped forest, soul sand valley, basalt deltas, Nether wastes).
- Nether surface rules and carvers (the Nether cave carver), from the data.
- Every feature type that the Nether biomes use and the overworld does not: basalt columns and pillars, delta features, netherrack replace blobs, glowstone, weeping and twisting vines, huge fungi, the Nether's ore placement, fire and soul fire patches, and the rest.
- The ceiling: features and carvers respect the logical height as vanilla does.

## Lighting

- No sky light: the engine stores and sends no sky light sections, and the client gets the "empty" masks the vanilla server sends.
- Block light as in the overworld, with lava and glowstone as the common sources.

## Testing

Integration tests assert what a client observes.

- A test client joins a Nether world and gets the Nether dimension type, then chunks whose blocks, biomes and block light match the reference, with no sky light.
- A plugin moves a player from the overworld to the Nether and back; each time the client gets the right dimension type and only the new world's chunks.
- Orewyn opens the Nether of a vanilla save from the same `path` as its overworld.
- `type = "minecraft:the_nether"` with `vanilla:overworld` stops the start with the supported types in the message.
- The parity check runs a sample of the Nether sets in `cargo xtask check` (not `--fast`); `cargo xtask parity --dimension nether --full` runs them all by hand.

## Benchmarks

- `world-explore` gains a Nether variant. Unit costs for Nether chunks go in [performance](../design/performance.md).

## Docs and decisions

- Update `docs/design/worlds.md` (dimension types) and `docs/guides/worlds.md` (add a Nether world).
- Update `docs/glossary.md`: dimension type.
- Update `README.md`, `docs/design/roadmap.md` (mark done when it is), and `cargo xtask docs`.
- An ADR for each decision. At least: dimension types in the world config, shared save folders, the `vanilla:worldgen` parent ID.

## Acceptance criteria

- [x] `cargo xtask check` passes, with the Nether parity sample. Proof: [every check on main at 70452223](https://github.com/orewyn/orewyn/actions/runs/53218927135): lint and every test, with the recordings required.
- [x] A vanilla client in a Nether world sees blocks, biomes and light that match vanilla for the same seed, without structures. Proof: the client joined a Nether ([orewyn/fallow#400](https://github.com/orewyn/fallow/issues/400)), the sets below pass, and `crates/orewyn/tests/it/reference_worlds.rs` compares what a client gets.
- [x] The full Nether `terrain` and `features` sets pass, apart from listed load-order chunks.
- [x] Orewyn opens the Nether of a vanilla save, and vanilla opens a Nether that Orewyn saved. Proof: `crates/orewyn/tests/it/nether_vanilla_save.rs`, and [this run](overworld.md#vanilla-opens-an-orewyn-world).
- [ ] The overworld parity still passes. Open in [orewyn/fallow#401](https://github.com/orewyn/fallow/issues/401), as in [overworld](overworld.md#acceptance-criteria).
- [x] Docs, ADRs and the glossary are updated as listed. Checked on 2027-01-02: the guides, terms and records are there. Design pages have since been split and merged by topic.

## How to work and report

1. ADRs. Dimension types in the config, the chunk model and the edge, tested with `example:flat`.
2. Lighting without sky light.
3. Move anything overworld-only in the noise code into the data path. Nether terrain to the `carvers` status, against the `terrain` set.
4. Nether features, against the `features` set.
5. Anvil folders and the vanilla round trip.
6. Benchmarks and docs.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. Portals are not part of this milestone, because they need block interaction. A portal milestone is not on the roadmap yet: the owner should place it (the blocks and players milestones are the likely home).
2. `vanilla:overworld` and `vanilla:nether` are two IDs under one parent in one crate, so an admin can turn one off and keep the other.
