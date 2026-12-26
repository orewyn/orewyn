# ADR-0073. Every template builds and tests itself

## Context

A first plugin should start from something that builds and passes its own tests.

## Decision

Each template under `templates/` has a `README.md`, a commented `orewyn.toml`, a `clippy.toml` with the disallowed types and at least one harness test. The `contract` template is a provider that defines and provides `example:greeter/api` and a consumer that requires it and handles "unavailable".

`cargo xtask check` runs the template tests, except with `--fast`.

## Consequences

A template cannot rot.
