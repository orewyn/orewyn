# 0621. No tests run before a push or a merge

Status: accepted (changes [ADR 0360](0360-check-what-changed-and-watch-main.md); its pause of merges is removed by [ADR 0673](0673-a-failing-main-does-not-pause-merges.md))

## Context

The `pre-push` hook ran the tests of what changed and of every crate that depends on it. Most crates reach the server binary and its integration tests, so a push took about 25 minutes. Main moved in that time, the merge hit a new conflict, and the next push ran the tests again. Pull requests stopped landing. The owner asked to skip the checks.

## Decision

- There is no `pre-push` hook. `pre-commit` still runs the static checks of what changed (`cargo xtask check --changed --fast`).
- `cargo xtask merge` needs no test run.
- Only the thread that watches main runs tests, with `cargo xtask check`. A failure pauses merges as before.
- `cargo xtask check --changed` stays, to run by hand.

## Consequences

- A push and a merge take as long as the commit hook at most.
- A broken test now reaches main. Main is red more often, and merges pause until it is fixed.
