# ADR-2825. A profile setting of the SDK keeps the plugins' bindings apart

## Context

The plugins with bindings of their own share one build folder, and a compiler flag that named the plugin kept the SDK of each apart ([ADR-2675](ADR-2675-the-build-of-main-holds-no-incremental-state.md)). A flag in `RUSTFLAGS` goes into the name of every crate, so each plugin compiled all the dependencies of the SDK again.

## Decision

When `CARGO_BUILD_BUILD_DIR` is set and a plugin has bindings of its own, `cargo orewyn` sets `codegen-units` of the `orewyn-sdk` package to a number made from the plugin's name. No compiler flag names the plugin. This replaces the flag of ADR-2675.

## Consequences

- Only the SDK and the plugin are compiled for each such plugin. The dependencies are compiled once for each profile.
- The setting replaces the `codegen-units` of the SDK that the plugin's profile states.
- A `build.build-dir` set in a cargo config file is not seen: the plugins then compile the SDK again on each run.
