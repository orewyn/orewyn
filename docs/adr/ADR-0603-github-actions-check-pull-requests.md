# ADR-0603. GitHub Actions checks pull requests

## Context

Standard runners are free for a public repository, anyone can open a pull request against one, and only contributors may start a run.

## Decision

- `.github/workflows/check.yml` runs for each pull request and each new main. Its jobs are the parts of `cargo xtask check`: the static checks (`--fast`), the tests of the changed files (`--changed --tests`), the full suite, the doc tests, the templates and the skill examples.
- The full suite is built once, as a nextest archive, and runs in shards.
- One job, `Result`, sums up the others. It is the only one that a ruleset requires.
- The settings of the repository decide who starts a run, and they hold even when a pull request changes the workflow. The job `Gate` also refuses a pull request from a fork, and `Result` then fails.
- No workflow uses `pull_request_target`, `workflow_run` or a comment as its trigger, no workflow reads a secret, and the token of each job only reads the code.
- Actions are locked and downloaded tools pinned ([ADR-0606](ADR-0606-actions-are-locked-in-a-lockfile.md)). The actions are GitHub's own and `Swatinem/rust-cache`.
- Only main writes the caches that other branches read.
- Mojang's data travels between jobs in the cache, never in an artifact, which anyone can download ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)).
- `actionlint` and `zizmor` check the workflows in the job `Lint`.
- Nothing runs while the repository is private.
- Until the owner says that a pull request waits for `Result`, merges do not wait for it and one thread watches main ([ADR-0197](ADR-0197-check-what-changed-and-watch-main.md)).

## Consequences

- A contribution from a fork is checked only after a contributor has read it and pushed it to a branch here.
- Only main makes the recordings, and a pull request before that skips the tests that read one. Main makes them for a new version of Minecraft, when a change to the recorders raises the number in the name of the cache, and when no run used the cache for a week.
- A step added to `cargo xtask check` must be added to the workflow too, unless it is a static check.
