# 0495. Every plugin lock file is committed

Status: accepted

## Context

The plugin crates outside the workspace have their own lock files, and the standards check holds them to the versions of the root `Cargo.lock` ([ADR 0282](0282-the-check-runs-its-tests-with-nextest.md)). The three anti-cheat crates ignored theirs in git. A clone had no lock file, so the first build resolved the newest versions of that day, and the next `cargo xtask check` in the same clone failed on them.

## Decision

Each plugin workspace under `plugins/` and `skills/` commits its `Cargo.lock`. The standards check refuses one that is missing or that an ignore rule keeps out of git, and `cargo xtask sync-locks` writes the lock file of each workspace, also one that has none yet.

## Consequences

Each clone builds the same versions, and a check gives the same result however often it runs. A change to the root `Cargo.lock` changes three more files. A new plugin workspace must commit its lock file.
