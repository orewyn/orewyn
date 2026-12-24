# 0086. The manifest is `orewyn.toml`, embedded when the package is built

Status: accepted

## Context

A package carries its manifests in the `orewyn:manifest` custom section ([ADR 0026](0026-manifest-in-a-custom-section.md)). The test plugins keep a `manifest.toml` and `cargo xtask plugins` appends the section. A third-party developer needs the same with one file and one command. The milestone asks the macro to embed the section. A custom section written from a Rust `static` lands in the core module, inside the component, but the host reads top-level sections only.

## Decision

- A crate's manifest is `orewyn.toml`, next to `Cargo.toml`. It has one `[[plugin]]` table for each plugin of the crate. Each table holds the keys of a manifest document ([ADR 0026](0026-manifest-in-a-custom-section.md)): `id`, `version`, `kind`, `roles`, `[permissions]`, `[scaling]`, `[queries]`, `[events]`, `[contracts]` and the rest.
- `#[orewyn::plugin]` reads `orewyn.toml` at compile time. It fails the build, with the file and the line, when the file does not parse, when a handler names an event that the plugin does not subscribe to, or when the code calls a contract that the plugin does not require.
- `cargo orewyn build` writes the section: it converts each `[[plugin]]` table to one manifest document and appends the documents with `orewyn::plugin::wasm_with_manifests`. It then reads the section back and checks the manifest against the imports and exports of the component.
- `ponytail:` the macro does not write the section itself. Upgrade path: none needed while `cargo orewyn build` is the only way to make a package; a native foundation parses the same TOML at compile time.

## Consequences

`cargo build` alone gives a component that the host refuses (no manifest). `cargo orewyn build` is the one way to make a package, which is what the guide teaches. No `unsafe` and no `link_section` appear anywhere in plugin code or the SDK.
