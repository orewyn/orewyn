# 0113. The orewyn-kit crate

Status: superseded by 0505

## Context

Plugin authors on Paper and Spigot use shared libraries for shapes, particle patterns, block text, cooldowns and schematics ([the kit design](https://github.com/orewyn/satchel/blob/main/docs/design/satchel.md)). orewyn's SDK is a thin layer over the host's WIT and adds no behaviour that the host does not have. These helpers are behaviour, but none of them calls the host: they compute positions, points and yes-or-no answers. Most of what consumes their output (placing blocks, showing particles) is not in the host yet.

## Decision

- A new crate, `crates/orewyn-kit`, holds the pure helpers. It is `no_std`, depends on no orewyn crate, and the layering check forbids it the host crates.
- The SDK re-exports it as `orewyn::kit`. A plugin depends on `orewyn-sdk` only, as before; the plugin layering rule is unchanged.
- The text helpers (MiniMessage tags, legacy codes, gradients) build the SDK's `Text`, so they live in `orewyn::text`, not in the kit.
- No Java code is ported. Rust dependencies must be MIT-compatible and `no_std`.
- When the host gains a feature that consumes kit output, the SDK wraps the host call in its own module; the kit does not change.

## Consequences

The helpers are tested natively without a WIT world, and the SDK stays a thin host layer. The kit's position types duplicate `orewyn-world`'s, because `orewyn-world` needs `std`; a conversion can be added when a crate needs both.
