# ADR-0850: CI runs only on ready pull requests

**Status:** Accepted
**Date:** 2026-12-28

## Context

Each push to a pull request starts a run, also while its work is not finished. The runners are shared with the merge queue.

## Decision

`Gate` refuses a draft, so no job that builds runs on it. `Result` still runs there and fails. Skipping it would not do: GitHub counts a skipped job as passed, and that answer would stay on the commit until the run of the ready pull request reaches `Result`.

`ready_for_review` starts the run. `converted_to_draft` starts one that runs nothing, which ends the run that goes on. A pull request whose work is not finished is a draft.

## Consequences

A draft shows a failed `Result`, from a job of some seconds. Its author gets no lint from CI before the pull request is ready, and runs `cargo xtask check --changed --fast` locally. The merge queue is unchanged.
