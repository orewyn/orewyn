# ADR-0693. A crate for each concern

## Context

Every edit of `orewyn` compiles all of it, because the compiler does work for a crate that grows with the size of the crate, whatever changed. [ADR-0312](ADR-0312-four-crates.md) allows no crate for that reason, and [ADR-0549](ADR-0549-release-builds-are-parallel-and-incremental.md) rules a split out.

## Decision

- A concern of `orewyn` that others build on is a crate of its own, named `orewyn-<concern>`, with its topics as nested modules. Faster builds are a reason for a crate, beside those of ADR-0312.
- `orewyn` re-exports each crate under the path that its module had. Code outside the crate keeps that path.
- Each world format, the database of the plugins, the config files and the telemetry registry are crates.
- A crate has a row in `CRATES` of the layering rules with the crates of the workspace it may depend on, its tests included. `cargo xtask check` refuses a crate without a row and a dependency that the row lacks.
- The integration tests that need only one crate and those below it are in `tests/it/` of that crate. Each crate still has one test binary ([ADR-0189](ADR-0189-the-check-runs-its-tests-with-nextest.md)).
- Code that leaves for plugins ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)) gets no crate. It stays a module of `orewyn` until it is removed.
- `orewyn-sdk`, `orewyn-shared` and `orewyn-macros` stay as they are.

## Consequences

- An item that another crate uses is `pub`, so `pub(crate)` no longer says that only `orewyn` sees it.
- An inherent method is in the crate of its type. Another crate adds a function or a trait.
- `#[non_exhaustive]` forces a catch-all arm on other crates, so an internal enum that they match does not have it.
- A crate with a change in its code still compiles every crate above it.
