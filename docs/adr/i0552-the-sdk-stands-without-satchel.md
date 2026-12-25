# i0552. The SDK stands without Satchel

Status: accepted

## Context

The SDK depended on Satchel ([ADR 0605](0605-satchel-in-its-own-repository.md)) and its calls took Satchel's types, so no plugin could use the core alone. Satchel is meant to be an optional library on top of the SDK ([the boundary](https://github.com/orewyn/satchel/blob/main/docs/design/boundary.md)).

## Decision

- orewyn never depends on Satchel: not the SDK, the instance, the tools, the templates, the tests or the test plugins. `cargo xtask check` refuses it. This replaces the dependency part of ADR 0605; Satchel stays in its own repository.
- The SDK has its own plain types: `orewyn::BlockPos` and `orewyn::Vec3`, `orewyn::particles` (`Particle`, `Data`, `Dot`, `Frame`) and `orewyn::npcs::{Npc, Skin}`. A particle's colour is the `orewyn::text::Rgb` that text already has, instead of a second colour type.
- The Sponge `.schem` reader and writer and the vanilla structure reader move to `orewyn-shared`, as `orewyn::schematic` and `orewyn::structure_file`. The instance exports with the same code, byte for byte, and Satchel builds on it.
- `orewyn::baked::generate` takes a closure that sets the blocks and heightmaps of the chunk, so a generator needs no blueprint type.
- What is a convenience and not a call to the host leaves the SDK for Satchel (orewyn/satchel#36): `ctx.paste`, the stamping of a blueprint, `text::mini`, `text::legacy` and `text::gradient`, `Npc::looking_at` and vector maths such as `rotate_yaw`.
- The guide and the skill of Satchel move to orewyn/satchel. The script that built a Cargo for Satchel's SHA-256 repository is gone.

## Consequences

The core is usable alone, and it builds with a released Cargo. A plugin that used `orewyn::satchel` depends on `satchel` itself once orewyn/satchel#36 is done. Until then, a plugin that needs one of the helpers that left stays on an older orewyn revision.
