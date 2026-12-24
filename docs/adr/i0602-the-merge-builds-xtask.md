# i0602. The merge builds xtask

Status: accepted

## Context

`cargo xtask` broke on main twice in one day: shared code imported `orewyn::protocol`, which only the `java` feature has. `xtask` builds without it, but a thread tests with every feature and need not run the static checks, so nothing on the way to main compiled what `xtask` compiles. A broken `xtask` stops the full check and every merge.

## Decision

`cargo xtask merge` merges the pull request into the latest main in `target/merge-check` and runs `cargo check` on `xtask` with its own features. It refuses the merge when that fails and main alone builds.

Moving `xtask` to a crate that does not use `orewyn` was not chosen: it reads the storage, the vanilla data and the model, and a new crate changes the workspace layout ([i0313](i0313-four-crates.md)). Scanning the changed lines for imports was not chosen: it cannot tell an import behind a `cfg` from one without.

## Consequences

- A merge takes as long as one `cargo check` of the `orewyn` crate longer.
- A merge made without `cargo xtask merge` is not guarded.
