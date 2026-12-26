# ADR-0386. The SDK stands without cooper

## Context

The core must be usable alone. cooper is an optional library on top of the SDK.

## Decision

- orewyn never depends on cooper: not the SDK, the instance, the tools, the templates, the tests or the test plugins. `cargo xtask check` refuses it. cooper lives in its own repository, with its guide and skill.
- The SDK has its own plain types: `orewyn::BlockPos`, `orewyn::Vec3`, `orewyn::particles` (`Particle`, `Data`, `Dot`, `Frame`) and `orewyn::npcs::{Npc, Skin}`. A particle's colour is the `orewyn::text::Rgb` that text has.
- The Sponge `.schem` reader and writer and the vanilla structure reader are in `orewyn-shared`, as `orewyn::schematic` and `orewyn::structure_file`. The instance exports with the same code.
- `orewyn::baked::generate` takes a closure that sets the blocks and heightmaps of the chunk, so a generator needs no blueprint type.
- A convenience that is not a call to the host belongs in cooper, not the SDK: pasting and stamping blueprints, text parsing and gradients, and helpers such as `Npc::looking_at` and vector maths.
