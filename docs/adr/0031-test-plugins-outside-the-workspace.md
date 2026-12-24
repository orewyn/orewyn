# 0031. Test plugins live outside the Cargo workspace

Status: accepted

## Context

Test and example plugins build for `wasm32-wasip2`, not for the host. The generated guest bindings for two worlds clash (`#[macro_export]`), so a build can hold only one world. Cargo unifies features across the packages of one build, so a workspace build would turn the features of all plugins on for all of them.

## Decision

- `plugins/` is its own Cargo workspace, excluded from the root workspace. Plugins depend only on `orewyn-guest`, which `cargo xtask layering` checks.
- `cargo xtask plugins` builds each plugin alone with `cargo build --release --target wasm32-wasip2 -p <name>` and writes packages with the manifest section to `test/plugins/target/packages/`. `cargo xtask check` runs it before the tests.
- Plugins are `no_std` and import no WASI ([ADR 0033](0033-handles-and-no-std-guests.md)).
- The integration tests read the built components and attach the manifest each test needs, so one component serves many tests.

## Consequences

A plugin build cannot break the host build, and the test components stay small (24 to 39 KB). The cost is a second target directory and one cargo call for each plugin.
