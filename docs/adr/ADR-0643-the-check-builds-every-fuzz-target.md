# ADR-0643. The check builds every fuzz target

## Context

The fuzz targets are outside the workspace and `cargo xtask fuzz` runs by hand, so a changed signature left `decision_lists` broken on main without a failing check ([#1969](https://github.com/orewyn/orewyn/issues/1969)).

## Decision

`cargo xtask check` runs `cargo check --bins --locked` on `test/fuzz` with the workspace's toolchain and target folder. With `--changed` it does so after a change to `crates/`, `test/fuzz/`, a `Cargo.*` file or the toolchain.

## Consequences

- The pre-commit hook and the check of a pull request catch a target that no longer builds. No nightly toolchain or cargo-fuzz is needed.
- The check needs a C++ compiler for `libfuzzer-sys`, and takes longer after a change to a crate.
- A target that builds can still fail to link under cargo-fuzz, or crash. Only `cargo xtask fuzz` finds that.
