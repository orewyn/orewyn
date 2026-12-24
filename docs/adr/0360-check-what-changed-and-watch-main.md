# 0360. A push checks what it changed; one thread checks main

Status: accepted (changes [ADR 0147](0147-hooks-install-themselves.md) and [ADR 0014](0014-pre-commit-checks-instead-of-ci.md); its bench gate step is removed by [ADR 0505](0505-performance-does-not-block-merges.md); its `pre-push` hook is removed by [ADR 0621](0621-no-tests-before-a-push.md); its merge pause is removed by [ADR 0673](0673-a-failing-main-does-not-pause-merges.md); its test selection is replaced by [ADR i0479](i0479-test-only-the-changed-files.md))

## Context

[ADR 0147](0147-hooks-install-themselves.md) runs every check before every push. That takes 35 minutes on four cores ([ADR 0282](0282-the-check-runs-its-tests-with-nextest.md)), in every thread that works at the same time, mostly on code the thread did not change. The owner asked that a thread check only what it changed and then merge, and that one thread run the full check against the latest main. GitHub offers no branch protection for this repository's plan, so nothing on the server can hold a merge back.

## Decision

- `cargo xtask check --changed` selects from what differs from the merge base with `origin/main`, by path alone:
  - a file of a crate: that crate and every crate that depends on it, for clippy, tests and doc tests;
  - `wit/`, `schema/`, `bench/`: the crates whose code names the folder, and their dependents;
  - `plugins/`, `examples/`, `templates/`, `skills/`, `docs/guides/`: the crates whose code names the folder;
  - other documents and agent files: no crate;
  - any other path, such as `Cargo.lock`: every crate, the templates and the skill examples.
- The templates and skill examples run when the plugin author's surface changes (the SDK crates, `cargo-orewyn`, the contracts, the templates, the skills). The bench gate runs when `bench/` or `orewyn-bench` changes. The static checks always run.
- Which crates read which folder comes from the source files, so there is no table to keep up to date; a test names the readers that must be found.
- The hooks use `--changed`: `pre-commit` with `--fast`, `pre-push` without.
- One thread runs `cargo xtask check` on the latest main, again after each new commit. When it fails, `cargo xtask main red <reason>` opens an issue labelled `main-broken`, and another thread fixes main. `cargo xtask main green` closes it.
- A pull request is merged with `cargo xtask merge <number>`, a squash merge that refuses while that issue is open, unless the pull request is labelled `fixes-main`. It also refuses a pull request that adds an ADR with a number main already uses: two pull requests can each pass alone and clash on a number. A `PreToolUse` hook in `.claude/settings.json` refuses the other ways to merge from an agent session.

## Consequences

- Most pushes take minutes. A change to a low crate such as `orewyn-protocol` still tests most of the workspace.
- Main can fail: a break that only shows across a boundary the paths do not see, two changes that are fine alone, or a slower curve. The full check finds it after the merge, and merges wait for the fix.
- The pause binds agent sessions and whoever uses `cargo xtask merge`. A person can still merge on GitHub.
