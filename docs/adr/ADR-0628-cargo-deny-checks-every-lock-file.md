# ADR-0628. cargo deny checks every lock file

## Context

The test plugins, the fuzz targets and the skill examples have lock files of their own, and `cargo deny` read only the root one. CI builds some of them.

## Decision

`.github/scripts/deny.sh` runs `cargo deny --locked` over each `Cargo.lock` that git holds, all with the root `deny.toml`. The Lint job and `advisories.yml` call it. `cargo xtask sync-locks` covers `test/fuzz` too. `deny.toml` allows the licence NCSA for `libfuzzer-sys` alone, which only the fuzz targets use.

## Consequences

A new lock file is checked without a change to CI. A change to the dependencies that leaves one of them stale fails Lint until `cargo xtask sync-locks` runs.
