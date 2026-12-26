# ADR-0207. Every plugin lock file is committed

## Context

A clone without a lock file resolves the newest versions of that day, and the next `cargo xtask check` fails on them.

## Decision

Each plugin workspace under `test/plugins/` and `skills/` commits its `Cargo.lock`. The standards check refuses one that is missing or that an ignore rule keeps out of git, and `cargo xtask sync-locks` writes the lock file of each workspace, also one that has none yet.
