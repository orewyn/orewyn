# ADR-0602. A thread runs only the tests it wrote

## Context

Parallel agent threads that run the tests of the changed files ship slowly and fill their disks with build output.

## Decision

- A thread runs only the tests it wrote in the change, by name, with the target named (`--test it` or `--lib`). The thread that watches main runs everything else.
- Before a merge a thread runs `cargo xtask check --changed --fast`, which runs no tests. A change to documentation or templates alone needs no checks.
- The `PreToolUse` guard of agent sessions refuses `cargo xtask check` without `--fast`, besides unnamed test runs.
- The dev profile writes no debug info.

## Consequences

- A change that breaks an older test is found on main, not before the merge.
- A backtrace names no lines unless `CARGO_PROFILE_DEV_DEBUG=line-tables-only` is set.
- `cargo xtask check --changed` with tests is for a person at a terminal.
