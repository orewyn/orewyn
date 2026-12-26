# ADR-0227. No tests run before a push or a merge

## Context

Tests in the hooks take so long that main moves in the meantime, and pull requests stop landing.

## Decision

- There is no `pre-push` hook. `pre-commit` runs the static checks of what changed (`cargo xtask check --changed --fast`).
- `cargo xtask merge` needs no test run.
- [ADR-0602](ADR-0602-threads-run-only-the-tests-they-wrote.md) says which tests a thread runs. The thread that watches main runs the rest.

## Consequences

A broken test can reach main.
