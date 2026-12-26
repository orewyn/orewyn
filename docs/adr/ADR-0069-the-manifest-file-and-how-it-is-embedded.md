# ADR-0069. Write the manifest in orewyn.toml and embed it at package time

## Context

A developer needs one manifest file and one command, and a custom section written from a Rust `static` lands in the core module, where the host does not read it.

## Decision

- A crate's manifest is `orewyn.toml` next to `Cargo.toml`, with one `[[plugin]]` table per plugin, holding the keys of a manifest document ([ADR-0024](ADR-0024-manifest-in-a-custom-section.md)).
- `#[orewyn::plugin]` reads it at compile time and fails the build, with file and line, when it does not parse, when a handler names an event the plugin does not subscribe to, or when the code calls a contract it does not require.
- `cargo orewyn build` writes the `orewyn:manifest` section, then reads it back and checks it against the component's imports and exports.

## Consequences

`cargo build` alone gives a component that the host refuses. Plugin code and the SDK need no `unsafe` and no `link_section`.
