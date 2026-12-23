# 0087. `cargo-orewyn` and its three commands

Status: accepted

## Context

A plugin with its own WIT contract needs a build step that runs the contract generator. A developer also has to learn the `wasm32-wasip2` build, the package step and the harness wiring before the first plugin. The milestone's goal is a first plugin in under one hour.

## Decision

- `cargo-orewyn` is a separate binary with three subcommands: `new <name> [--template extension|contract|scoped]`, `build [--release]` and `test [--replay <file>]`.
- It adds nothing that cargo already does. Each command prints the cargo command that it runs.
- `build` fails fast, with the file and the line, on a manifest error, on a missing `wasm32-wasip2` target (with the `rustup` line that fixes it), and on a component that imports an interface that its permissions do not grant.
- It uses no network except what cargo does to fetch dependencies.
- `new` copies a template from the orewyn checkout that the SDK dependency points at, so a developer needs no other download.
- `test` builds the package, then runs `cargo test` with `OREWYN_PACKAGE` pointing at it. The harness reads that variable in `.plugin_under_test()`.

## Consequences

One command with three subcommands keeps the getting-started guide short. A developer can drop `cargo orewyn` later and run the printed cargo commands by hand.
