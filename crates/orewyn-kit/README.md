# orewyn-kit

Preview: this API changes before 0.7.3.

Pure helpers for orewyn plugins. The SDK re-exports the crate as `orewyn::kit`, so plugin code writes `orewyn::kit::shapes::sphere(...)` and does not depend on this crate itself. The plan and the survey of the libraries it stands in for are in [the kit design](../../docs/design/sdk-kit.md); the guide is [kit.md](../../docs/guides/sdk/kit.md).

| Module | What it gives |
|---|---|
| `geom` | `BlockPos`, `Vec3`, `Facing` |
| `npc` | A player NPC as data: name, place, skin, pose, `looking_at`; the SDK spawns it with `ctx.spawn_npc` |
| `schematic` | Read Sponge schematics (`.schem`, versions 2 and 3): size, offset, palette, blocks; gzip through `miniz_oxide` |
| `shapes` | Block positions of cuboids, walls, edges, spheres, cylinders, circles and lines, capped at `MAX_BLOCKS` |
| `blocktext` | Text to blocks: a string in one of five bitmap fonts (`classic` is the 8×8 of `font8x8`, MIT; `tiny`, `pixel`, `serif` and `banner` are in [`fonts/`](fonts/)) or your own, fixed or proportional, scaled, on a wall or a floor |
| `cooldowns` | `Cooldowns<K>` and `RateLimit<K>`, in ticks from `ctx.tick()`, savable in a save hook |
| `patterns` | Points for particle effects: curves, surfaces, solids, text and character art, capped at `MAX_POINTS` |
| `fx` | Animated particle effects: `Layer`, `Effect`, `Frame`, `Stage`, gradients, particle options, presets ([guide](../../docs/guides/sdk/effects.md)) |

The example lobby (`plugins/example/lobby`) is a demo of every module.

Rules: a helper computes and never calls the host; `no_std`; the same input gives the same output in a documented order; every helper that can yield many items has a limit and fails fast. The crate depends on no orewyn crate ([ADR 0113](../../docs/adr/0113-the-orewyn-kit-crate.md)).
