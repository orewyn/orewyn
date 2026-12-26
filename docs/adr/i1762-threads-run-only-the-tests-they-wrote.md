# i1762. A thread runs only the tests it wrote

Status: accepted (changes [ADR i0479](i0479-test-only-the-changed-files.md))

## Context

Parallel threads shipped slowly. [ADR i0479](i0479-test-only-the-changed-files.md) runs the tests of the changed files, and in one change that was several runs of ten minutes each. A thread also ran out of disk: after a few builds of different targets and features a build folder held more than 30 GB. Measured on 4 cores, a first build of the test target `it` took 406 s and 9.1 GB, and a rebuild after one edit took 78 s with every test target and 50 s with that one.

## Decision

- A thread runs only the tests it wrote in the change, by name, with the target named (`--test it` or `--lib`). The thread that watches main runs everything else.
- Before a merge a thread runs `cargo xtask check --changed --fast`, which runs no tests. A change to documentation or templates alone needs no checks.
- The `PreToolUse` guard of agent sessions refuses `cargo xtask check` without `--fast`, besides unnamed test runs.
- The dev profile writes no debug info.

## Consequences

- A change that breaks an older test is found on main, not before the merge.
- A backtrace names no lines unless `CARGO_PROFILE_DEV_DEBUG=line-tables-only` is set. A panic message still does.
- `cargo xtask check --changed` with tests stays for a person at a terminal.
