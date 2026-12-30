# ADR-2480. Refuse public items that only tests name

## Context

The unused code check of [ADR-0539](ADR-0539-refuse-copied-and-unused-code.md) takes any other mention of a name as a use, so a test alone keeps dead code alive. Some code is for tests on purpose: the test client, the scenario API of the harness, the simulation of the kernel, the way in for the fuzz targets.

## Decision

A `pub` item fails when its name stands once outside tests, unless it is marked as a test surface. Tests are the files of `test/`, `tests/` and `benches/`, the files named `tests.rs`, the items and modules under `#[cfg(test)]`. A file whose name merely ends in `tests.rs` is not one.

A mark states its reason: `// test surface: <reason>` on the line above an item, `//! test surface: <reason>` in the module docs of a file, or `test-surface = "<reason>"` in `[package.metadata.standards]` of a crate. A mark of an item or a file that excuses nothing fails.

## Consequences

- The check goes by name, so an item that shares its name with one that the code uses is missed.
- A plugin under `test/` is a test: what only it names needs a mark, unless its crate has `public-api = true`.
