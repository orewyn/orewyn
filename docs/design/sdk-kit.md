# The SDK kit: helpers for plugin authors

Preview: this API changes before 0.7.3.

Paper and Spigot plugin authors lean on a handful of shared libraries for the work every minigame repeats: shapes and particle patterns, big text made of blocks, rich text formatting, cooldowns, schematics, scoreboards and menus. orewyn's SDK offers the same helpers as `orewyn::kit` and `orewyn::text`, so a plugin author does not copy them into each plugin. This file records what was surveyed, what was chosen, and what waits for host features.

## Rules for the kit

- **Pure.** A kit helper computes; it never calls the host. It turns inputs (a centre, a radius, a string, a tick) into outputs (positions, points, text). When the host gains the feature that consumes the output (block placing, particles), the SDK wraps that call in its own module, and the kit stays as it is.
- **`no_std`, deterministic.** The same input gives the same output on every instance and in every replay. Outputs come in a documented order. No hash maps.
- **Bounded.** Every helper that can produce many items has a limit and fails fast with an error instead of growing without end; a plugin call has a deadline and a memory limit ([limits](../guides/sdk/limits.md)).
- **Written for orewyn.** The libraries below are references for what plugin authors expect. No Java code is ported. Rust dependencies must be MIT or a licence compatible with MIT, `no_std`, and free of `unsafe` that we would have to review.

## Survey

| Library | Ecosystem | Licence | What authors use it for | orewyn |
|---|---|---|---|---|
| [XSeries](https://github.com/CryptoMorin/XSeries) (XParticle, ParticleDisplay) | Bukkit | MIT | Particle shapes: circles, helices, spheres, lines, polygons | Points: `kit::patterns`, shown with `ctx.particle` (0.0.11) |
| [WorldEdit](https://github.com/EngineHub/WorldEdit) | Bukkit, Fabric | GPL-3.0 | Shapes (sphere, cylinder, walls), schematics | Idea only, no code: GPL is not compatible with MIT. Shapes in `kit::shapes` |
| [Sponge Schematic Specification](https://github.com/SpongePowered/Schematic-Specification) v3 | Format | No licence file; a file format spec | The `.schem` format that WorldEdit and FAWE write | `kit::schematic` reader, written from the spec |
| [Adventure](https://github.com/KyoriPowered/adventure) and MiniMessage | Paper | MIT | Text components; `<red>`, `<bold>`, `<gradient>` tags | `orewyn::text::mini`, a subset of the tag syntax |
| Legacy `&` colour codes | Bukkit | n/a (client format) | Config files written as `&aHello &lWorld` | `orewyn::text::legacy` |
| [FastBoard](https://github.com/MrMicky-FR/FastBoard) | Bukkit | MIT | Flicker-free sidebar scoreboards | `ctx.sidebar` changes only the lines that changed (0.0.11) |
| [ParticleSFX](https://github.com/hazeldritch/ParticleSFX) | Bukkit | Not read (ideas only) | Shapes, rotation, particle options, images, text | `kit::patterns` and `kit::fx`; no code ported |
| [triumph-gui](https://github.com/TriumphTeam/triumph-gui) | Bukkit | MIT | Chest menus with click handlers, pagination | Waits for inventories (0.2.2) |
| Cooldown maps (hand-written in most plugins) | Any | n/a | Ability and command cooldowns | `kit::cooldowns`, measured in ticks |
| [font8x8](https://crates.io/crates/font8x8) | Rust | MIT | 8×8 bitmap glyphs for ASCII and Latin-1 | Dependency of `kit::blocktext`: the `classic` font |
| [libm](https://crates.io/crates/libm) | Rust | MIT | `sin`, `cos`, `sqrt` in `no_std` | Dependency of `kit::patterns` and `kit::shapes` |
| [miniz_oxide](https://crates.io/crates/miniz_oxide) | Rust | MIT OR Zlib OR Apache-2.0 | Inflate, `no_std` with `alloc` | Dependency of `kit::schematic` |

Licences were read from each project's repository or crates.io page on 2026-12-21.

## Chosen set

| Module | What it gives | Status |
|---|---|---|
| `kit::geom` | `BlockPos`, `Vec3`, `Facing`: the kit's own neutral position types (the SDK cannot use `orewyn-world`, which needs `std`) | Built |
| `kit::shapes` | Block positions of a cuboid, its walls or its edges, a sphere, a cylinder, a circle and a line, filled or hollow, in a fixed order, capped at `shapes::MAX_BLOCKS` | Built |
| `kit::patterns` | Points for particle effects: curves, surfaces, solids, text and character art | Built |
| `kit::fx` | Animated particle effects: layers, keyframes, gradients, particle options, a stage that runs them, presets ([ADR 0480](../adr/0480-particle-batches.md), [guide](../guides/sdk/effects.md)) | Built |
| `kit::npc` | A player NPC as data: name, place, skin, pose; the SDK spawns it with `ctx.spawn_npc` ([ADR 0485](../adr/0485-player-npcs.md)) | Built |
| `kit::blocktext` | Text to blocks: a string drawn with one of five fonts or a parsed custom one ([ADR 0500](../adr/0500-block-text-fonts.md)), proportional spacing, a scale, on a vertical or horizontal plane facing a direction | Built |
| `text::mini`, `text::legacy`, `text::gradient` | Parse MiniMessage-style tags and `&` codes into `Text`; colour a text with a gradient | Built |
| `kit::cooldowns` | `Cooldowns<K>`: per-key cooldowns in ticks from `Ctx::tick`, and `RateLimit<K>`: at most N uses in a window of ticks, both savable in a save hook | Built |
| `kit::schematic` | Read a Sponge `.schem`, versions 2 and 3 (gzip, NBT): size, offset, palette, blocks in order | Built |

The kit is a separate crate, `orewyn-kit`, re-exported by the SDK as `orewyn::kit` ([ADR 0113](../adr/0113-the-orewyn-kit-crate.md)). The text helpers live in the SDK's `text` module because they build the SDK's `Text`.

## What waits for host features

Not built in the kit. Each becomes a thin SDK wrapper over the kit when its host feature lands. Styled messages, the action bar, titles, boss bars, the sidebar, teams and particles landed in [0.0.11](../milestones/0.0.11.md) ([ADR 0118](../adr/0118-host-display.md)).

| Helper | Needs from the host | Roadmap |
|---|---|---|
| Place a shape, block text or a schematic | A plugin call that sets blocks, in a bounded batch | 0.2.1: `ctx.set_blocks` exists (at most 32768 a tick); the wrapper over the kit shapes is not built |
| Players near a point | A call for every player within view | A plugin filters by the positions it knows and calls `ctx.show` for each |
| Chat with formatting | Chat messages as events, with text components | 0.2.4 (chat) |
| Menus (triumph-gui) | Open an inventory, click events, cancel | 0.2.2 (inventories) |
| Holograms | Display entities | 0.3.0 (entities) |
| Schematic block entities and entities | Block entity data and entity spawning | 0.2.2, 0.3.0 |
