# ADR-0730. CI runs the tests of the change and no full suite

## Context

The account has 20 runners and often uses all of them. The full suite and the jobs beside it ran after each merge and each pull request, and took most of the runner minutes. The code is splitting into one crate for each concern.

## Decision

GitHub Actions runs no full suite, on pull requests or on main. A pull request runs the whole test suite of each crate that it changed, and of each crate that reads a changed input. `orewyn` still holds most tests, so for it only the tests written in or beside each changed file run. The templates and the skill examples build after a change to the SDK, its macros or the contracts. This changes [ADR-0348](ADR-0348-test-only-the-changed-files.md), [ADR-0611](ADR-0611-only-the-tests-of-the-change-block-a-merge.md) and [ADR-0629](ADR-0629-templates-inform-and-main-s-jobs-wait-alone.md).

## Consequences

- A run uses two runners at a time instead of up to nine.
- A change can break a test of a crate that depends on it, and no job shows it until a later change runs that test.
- As tests move out of `orewyn` into their crates, more of them run as whole suites.
