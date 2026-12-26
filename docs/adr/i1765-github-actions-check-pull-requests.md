# i1765. GitHub Actions checks pull requests

Status: accepted (changes [ADR 0014](0014-pre-commit-checks-instead-of-ci.md); how actions are pinned is changed by [ADR i1842](i1842-actions-are-locked-in-a-lockfile.md))

## Context

[ADR 0014](0014-pre-commit-checks-instead-of-ci.md) put off CI while the repository was private and its minutes were paid. Standard runners are free for a public repository, which this one will be. The owner wants pull requests checked there: lints, the tests of the change and the full suite, in shards and with caches. Anyone can open a pull request against a public repository, and only contributors may start a run.

## Decision

- `.github/workflows/check.yml` runs for each pull request and each new main. Its jobs are the parts of `cargo xtask check`: the static checks (`--fast`), the tests of the changed files (`--changed --tests`), the full suite, the doc tests, the templates and the skill examples.
- The full suite is built once, as a nextest archive, and runs in shards.
- One job, `Result`, sums up the others. It is the only one that a ruleset requires, so jobs can change without a change to the settings.
- Two things keep strangers out. The settings of the repository decide who starts a run ([guide](../guides/github-actions.md#before-the-repository-is-public)): they hold even when a pull request changes the workflow. The job `Gate` also refuses a pull request from a fork, and `Result` then fails.
- No workflow uses `pull_request_target`, `workflow_run` or a comment as its trigger, no workflow reads a secret, and the token of each job only reads the code.
- Every action is pinned to a commit and every downloaded tool to a checksum. The actions are GitHub's own and `Swatinem/rust-cache`.
- Only main writes the caches that other branches read. GitHub keeps what a pull request writes apart.
- Mojang's data travels between jobs in the cache, never in an artifact, which anyone can download ([ADR 0012](0012-vanilla-data-not-committed.md)).
- `actionlint` and `zizmor` check the workflows in the job `Lint`.
- Nothing runs while the repository is private.
- Until the owner says that a pull request waits for `Result`, merges go on as before and one thread watches main ([ADR 0360](0360-check-what-changed-and-watch-main.md)).

## Consequences

- A pull request shows what it breaks before the merge, on a clean machine.
- A contribution from a fork is checked only after a contributor has read it and pushed it to a branch here.
- Only main makes the recordings, and a pull request before that skips the tests that read one. Main makes them for a new version of Minecraft, when a change to the recorders raises the number in the name of the cache, and when no run used the cache for a week.
- A step added to `cargo xtask check` must be added to the workflow too, unless it is a static check.
