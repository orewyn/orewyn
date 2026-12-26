# ADR-0022. The kernel runs plugins through a trait

## Context

The kernel must not depend on how a plugin is run.

## Decision

The kernel never calls Wasmtime. It runs plugins through the `PluginInstance` trait, which `orewyn::plugin::host` implements for WebAssembly and first-party code implements for native plugins.

`cargo xtask check` enforces that only `plugin::host` uses Wasmtime and that neither the kernel nor the host reaches the edge ([ADR-0312](ADR-0312-four-crates.md)).

## Consequences

Only the host changes when Wasmtime does.
