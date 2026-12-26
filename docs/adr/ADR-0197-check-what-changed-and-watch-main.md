# ADR-0197. One thread checks main, and merges go through `cargo xtask merge`

## Context

A full check in every thread costs much time on code the thread did not change, and GitHub cannot hold a merge back on this repository's plan.

## Decision

- One thread runs the full `cargo xtask check` on the latest main, again after each new commit ([ADR-0243](ADR-0243-a-failing-main-does-not-pause-merges.md)).
- A pull request is merged with `cargo xtask merge <number>`, a squash merge. It refuses a pull request that adds an ADR with a number that main already uses. A `PreToolUse` hook in `.claude/settings.json` refuses the other ways to merge from an agent session.
- `cargo xtask check --changed` selects from what differs from the merge base with `origin/main`, by path alone. Clippy covers each changed crate and every crate that depends on it. Which crates read a shared folder comes from the source files, not from a table. [ADR-0348](ADR-0348-test-only-the-changed-files.md) and [ADR-0602](ADR-0602-threads-run-only-the-tests-they-wrote.md) decide which tests run.

## Consequences

- Main can fail: a break across a boundary that the paths do not see, or two changes that are fine alone. The full check finds it after the merge.
- The hook binds agent sessions only. A person can still merge on GitHub.
