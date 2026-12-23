# 0092. Three templates and one broken example

Status: accepted

## Context

A first plugin should start from something that builds and passes its own tests.

## Decision

- `templates/extension`: one event handler with a Set decision, one shared component, one query. Instance scope.
- `templates/contract`: a workspace with a provider that defines and provides `example:greeter/api` and a consumer that requires it and handles "unavailable". Instance scope.
- `templates/scoped`: state keyed by world or region, the message bus, merge, split, save and restore hooks. `safe = ["region"]`.
- `templates/tests/wrong-scope` declares world-safe and counts across worlds in memory. It is for the harness's own tests and `cargo orewyn new` does not offer it.
- Each template has a `README.md`, a commented `orewyn.toml`, a `clippy.toml` with the disallowed types, and at least one harness test (`.at_every_declared_scope()` in `scoped`).

## Consequences

The template tests run in `cargo xtask check`, not `--fast`, so a template cannot rot.
