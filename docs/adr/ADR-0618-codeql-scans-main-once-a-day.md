# ADR-0618. CodeQL scans main once a day

## Context

GitHub's default setup of CodeQL scans each pull request and each new main, and the setup has no other choice of when. One scan of the Rust code takes about 20 minutes, and the scans held most of the runners that the checks of [ADR-0611](ADR-0611-only-the-tests-of-the-change-block-a-merge.md) wait for.

## Decision

`codeql.yml` scans the Rust code and the workflows on main once a day. The default setup is off. The jobs of this workflow may write security findings, which is the one write permission in the workflows of [ADR-0603](ADR-0603-github-actions-check-pull-requests.md).

## Consequences

- A finding shows up to a day after the merge that brought it, not in the pull request.
- While the default setup is on, GitHub refuses the findings of this workflow.
