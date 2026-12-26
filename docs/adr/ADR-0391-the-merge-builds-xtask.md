# ADR-0391. `cargo xtask merge` builds xtask with its own features

## Context

`xtask` builds without the `java` feature that threads test with, and a broken `xtask` stops the full check and every merge. A scan of imports cannot tell one behind a `cfg`, and moving `xtask` to its own crate changes the workspace layout.

## Decision

`cargo xtask merge` merges the pull request into the latest main in `target/merge-check` and runs `cargo check` on `xtask` with its own features. It refuses the merge when that fails and main alone builds.

## Consequences

- A merge takes one `cargo check` of the `orewyn` crate longer.
- A merge made without `cargo xtask merge` is not guarded.
