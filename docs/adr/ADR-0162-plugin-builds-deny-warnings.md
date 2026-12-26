# ADR-0162. Plugin builds deny warnings

## Context

A plugin with its own WIT compiles generated bindings inside `orewyn-sdk`, a path that Clippy on the host never builds.

## Decision

- The generated module of `orewyn-sdk` has the same allow list as the bindings of `orewyn_shared::guest`.
- The builds of plugins that `cargo xtask` starts set `RUSTFLAGS="-D warnings"`.
- A `cargo-orewyn` test builds a plugin with its own contracts the same way.

## Consequences

A warning in the SDK, in generated bindings or in a template fails the checks.
