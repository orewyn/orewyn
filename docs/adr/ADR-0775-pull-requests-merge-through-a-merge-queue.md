# ADR-0775. Pull requests merge into main through a merge queue

## Context

Many pull requests merge each day, and each is checked against the main that it saw. Two that pass alone can fail together, or take the same ADR number, and then main is broken until a fix lands.

## Decision

The ruleset of main requires GitHub's merge queue, with squash merges. This changes how [ADR-0728](ADR-0728-a-merge-waits-for-the-result-check.md) is applied.

- `Lint` and `Tests of the change` run again for each group of the queue, on the pull request merged into main and into those ahead of it. `Result` of that run decides the merge.
- `cargo xtask merge` adds a pull request to the queue. It no longer checks the pull request itself: `Lint` of the group builds `xtask` ([ADR-0391](ADR-0391-the-merge-builds-xtask.md)) and refuses a number used twice ([ADR-0622](ADR-0622-a-record-with-a-clashing-number-is-renumbered.md)) and conflict markers ([ADR-0706](ADR-0706-no-merge-with-conflict-markers.md)).

## Consequences

- A merge waits for a second run of the checks.
- A failing main now holds merges, unlike in [ADR-0243](ADR-0243-a-failing-main-does-not-pause-merges.md), when the failure shows in the checks of a group. The fix passes, because it is checked as merged into main.
- A pull request with a merge conflict still needs main merged into its branch.
