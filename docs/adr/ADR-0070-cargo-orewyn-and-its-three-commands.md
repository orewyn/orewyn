# ADR-0070. Give plugin authors cargo orewyn with three commands

## Context

A first plugin should not require learning the Wasm build, the package step and the harness wiring first.

## Decision

`cargo-orewyn` has three subcommands and adds nothing that cargo already does; each prints the cargo command it runs.

- `new <name> [--template plugin|contract|provider|mob]` copies a template from the orewyn checkout of the SDK dependency.
- `build [--release]` fails fast, with file and line, on a manifest error, a missing `wasm32-wasip2` target (with the `rustup` line that fixes it) or an import that the permissions do not grant.
- `test [--replay <file>]` builds the package, then runs `cargo test` with `OREWYN_PACKAGE` pointing at it, which the harness reads in `.plugin_under_test()`.

It uses no network except what cargo does to fetch dependencies.

## Consequences

A developer can drop it later and run the printed cargo commands.
