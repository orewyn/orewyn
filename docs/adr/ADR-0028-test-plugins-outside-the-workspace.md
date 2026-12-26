# ADR-0028. Keep test plugins outside the Cargo workspace

## Context

Plugins build for `wasm32-wasip2`, the bindings of two worlds clash, and Cargo would unify features across all packages of one build.

## Decision

- `test/plugins/` is its own Cargo workspace, excluded from the root one.
- `cargo xtask plugins` builds each plugin alone with `cargo build --release --target wasm32-wasip2 -p <name>` and writes the packages, with their manifest section, to `test/plugins/target/packages/`. `cargo xtask check` runs it before the tests.
- Test plugins are `no_std` and import no WASI ([ADR-0030](ADR-0030-handles-and-no-std-guests.md)).

## Consequences

A plugin build cannot break the host build, at the cost of a second target directory and one cargo call for each plugin.
