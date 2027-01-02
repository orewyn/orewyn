# Milestone: the end

This is the prompt for the End milestone. It follows the roadmap entry "The End". The far field is the plot at the edge of the farm, past everything else: the End is the last world a player reaches.

Status: done on 2026-12-22 (planned on 2026-12-21). `vanilla:end` matches the vanilla server for three seeds in blocks, biomes and light, and the two servers open each other's saves. The real client has joined it ([orewyn/fallow#400](https://github.com/orewyn/fallow/issues/400)).

---

You are a senior Rust engineer. You build the End milestone of Orewyn, on top of the Nether milestone. Read `AGENTS.md`, `docs/design/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: an admin adds an End world with one config table, and a vanilla client sees the same End that the vanilla server makes for the same seed: the central island, the obsidian spikes, the outer islands and their chorus plants, block for block, except structures and what the dragon fight builds.

Project context:

- The overworld milestone built the generation machinery for the overworld; the Nether milestone added dimension types and the Nether.
- Vanilla generates the End with the noise settings `minecraft:end`, the `end_islands` density function (seeded by its own simplex noise), the End biome source (which picks biomes from that function, not from multi-noise), no carvers that change blocks in practice, and features: the end spikes (their positions and heights come from the world seed), chorus plants, end islands, the end gateway features.
- The vanilla dragon fight places the exit portal and the gateways, and resets the spikes' crystals. The fight is the End mobs milestone.

## Can start

- After step 1 of the Nether milestone (dimension types) and step 1 of track E of the overworld milestone (the feature pipeline). It can run in parallel with the rest of the Nether milestone: it touches different modules of `crates/orewyn/src/vanilla` and adds one dimension type.

## Scope

In scope:

- `type = "minecraft:the_end"`, with the End dimension type in the join and `respawn` packets.
- `vanilla:end`: a generator ID under `vanilla:worldgen` with the End noise settings, the `end_islands` density function, the End biome source, its surface and its features.
- The end spike data: their positions, radii, heights and cages from the world seed, the vanilla way, as a function that the end mobs milestone will reuse.
- Anvil: the End's folder in a vanilla save.
- Reference chunks for the End: `terrain` and `features` sets.

Out of scope:

- The dragon fight and everything it places: the exit portal, the gateways that appear when the dragon dies, the end crystals, the dragon itself (the End mobs milestone). The reference recorder removes them: the chunks that the fight changes in the recorded world are listed and skipped, and the check says how many.
- End cities and their ships (the structures milestone). End portals and travel between worlds (see the open question in the Nether milestone).
- Shulkers and endermen (the entities and mobs milestones).

## Generation

- The `end_islands` density function with its own simplex noise and seed, bit-exact.
- The End biome source: the end, the highlands, the midlands, the small islands and the barrens, chosen as vanilla chooses them.
- Features: end spikes (obsidian, iron bars cages), chorus plants, the end island feature, the end gateway return feature where vanilla's generation places it, and the rest the End biomes use.
- Lighting: the End has sky light settings of its own in the dimension type; the light engine reads them from the data.

## Testing

Integration tests assert what a client observes.

- A test client joins an End world and gets the End dimension type, then chunks that match the reference.
- The spikes: for three seeds, the ten spike positions, radii and heights equal the reference.
- A world with `type = "minecraft:the_end"` and `vanilla:nether` stops the start.
- The parity check runs a sample of the End sets in `cargo xtask check` (not `--fast`); `cargo xtask parity --dimension end --full` runs them all.
- The overworld and Nether parity still pass.

## Docs and decisions

- Update `docs/design/worlds.md`, `docs/guides/worlds.md` (add an End world), `README.md`, `docs/design/roadmap.md` (mark done when it is), `cargo xtask docs`.
- Update `docs/design/parity.md`: the chunks that the dragon fight changes and how the check skips them.
- An ADR for each decision. At least: what the recorder does with the dragon fight's blocks.

## Acceptance criteria

- [x] `cargo xtask check` passes, with the End parity sample. Proof: [every check on main at 70452223](https://github.com/orewyn/orewyn/actions/runs/53218927135): lint and every test, with the recordings required.
- [x] A vanilla client in an End world sees blocks, biomes and light that match vanilla for the same seed, without structures and the dragon fight's blocks. Proof: the client joined an End ([orewyn/fallow#400](https://github.com/orewyn/fallow/issues/400)), the sets below pass, and `crates/orewyn/tests/it/reference_worlds.rs` compares what a client gets.
- [x] The full End sets pass, apart from listed chunks. Proof: [all 3,264 chunks of three seeds, with no difference in blocks or light](https://github.com/orewyn/fallow/issues/401#issuecomment-8172158637).
- [x] Orewyn opens the End of a vanilla save, and vanilla opens an End that Orewyn saved. Proof: `crates/orewyn/tests/it/reference_worlds.rs`, and [this run](overworld.md#vanilla-opens-an-orewyn-world).
- [x] Docs, ADRs and the glossary are updated as listed. Checked on 2027-01-02: the guides and terms are there. The dragon fight has no record of its own: the recorder has no player, so the fight builds nothing ([parity](../design/parity.md#reference-chunks)). Design pages have since been split and merged by topic.

## How to work and report

1. ADRs. The End dimension type and the recorder's handling of the dragon fight.
2. `end_islands` and the biome source, against the `terrain` set.
3. Spikes, then the other features, against the `features` set.
4. Anvil folders and the vanilla round trip. Docs.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
