# ADR-0721. A merge into main waits for the Result check

## Context

A pull request could merge before its checks ended, or after they failed, so main took changes that did not pass the lints or their own tests.

## Decision

The ruleset of main requires the status check `Result` from GitHub Actions. This changes [ADR-0227](ADR-0227-no-tests-before-a-push.md): tests run before a merge, on GitHub and not in a hook.

- `Result` reports on every pull request: no path filter holds back the workflow, and a change to documents alone passes with the lints.
- `Result` also runs when a run is cancelled, and fails then, because GitHub counts a skipped check as passed.
- The full suite does not block a merge.
- A branch need not be up to date with main.
- A thread still runs only the tests that it wrote.

## Consequences

- A merge waits for the lints and the tests of the change, which takes several minutes, or longer after a change that everything depends on.
- When a failure of main fails the check of other pull requests, they wait for the fix.
- A pull request from a fork cannot merge. Push its commits to a branch of this repository.
