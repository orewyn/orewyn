# ADR-3057. Pull requests merge without a queue and main runs every test

## Context

The merge queue of [ADR-0775](ADR-0775-pull-requests-merge-through-a-merge-queue.md) ran every test on each pull request merged into main before it merged. The repository merges without the queue.

## Decision

- The ruleset of main requires `Result` on the pull request, with no merge queue, and does not require the branch to be up to date.
- A pull request runs Lint and every test that its change can break, as [ADR-2654](ADR-2654-a-pull-request-runs-what-it-can-break-and-the-queue-every-test.md) picks them: a changed crate runs its whole suite and that of every crate that depends on it, and a path that no rule knows runs every test.
- Only main runs every test: after each push of code, once a night and by hand. One run of a push goes at a time, and of those that wait only the latest.
- `cargo xtask merge` merges a pull request whose checks passed, and else turns on auto-merge.

This replaces ADR-0775 and [ADR-2632](ADR-2632-the-check-ends-replaced-queue-runs.md), and changes ADR-2654.

## Consequences

- A test that the selection misses, and two pull requests that pass alone and fail together, break main. The run on main shows it after the merge, and a fix follows.
- A pull request can merge on checks that ran against an older main. To require an up-to-date branch would close that gap, but then each merge sends every other open pull request back to its checks.
- A run on main can cover several merges. Its failure does not name the one that broke it.
