# 0214. Plugin builds deny warnings

Status: accepted (2026-12-22)

## Context

A plugin with its own WIT compiles the bindings that `cargo orewyn build` generates inside
`orewyn-sdk`. The SDK only allowed `unsafe_code` there, so a plugin author saw
`trivial_numeric_casts` warnings from generated code. Clippy runs on the host and never builds
that path, so no check caught it.

## Decision

- The generated module of `orewyn-sdk` has the same allow list as the bindings of `orewyn-guest`.
- The builds of plugins that `cargo xtask` starts set `RUSTFLAGS="-D warnings"`.
- A `cargo-orewyn` test builds an example with its own contracts the same way.

## Consequences

A warning in the SDK, in generated bindings, in an example or in a template fails the checks.
