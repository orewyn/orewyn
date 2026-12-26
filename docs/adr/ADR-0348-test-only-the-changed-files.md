# ADR-0348. `check --changed` picks tests by file

## Context

Picking tests by crate runs most of the workspace after a change to a low crate or to `Cargo.lock`.

## Decision

- `cargo xtask check --changed` picks tests by file, from paths and file text alone:
  - a source file: the unit tests of its module and of the `tests` modules in it, and its doc tests;
  - a test file: its module; a test helper: the modules that use it;
  - a test plugin: the test modules that name it;
  - a manifest, a lock file, a document or a contract: none.
- Only the targets that hold those tests are built. Clippy still covers the dependents.
- The templates run only when the templates or `cargo-orewyn` change, and the skill examples only when an example changes.
- `cargo xtask check` without `--changed` or `--fast` refuses to run unless `OREWYN_FULL_CHECK` is set, which only the thread that watches main does.
- A `PreToolUse` hook (`.claude/test-guard.sh`) refuses `cargo test` and `cargo nextest run` that name no test or take the whole workspace.

## Consequences

- The codegen and contracts checks run only after a change to their inputs, output or generator. The guest bindings are marked `rustfmt::skip`, because their generator formats them.
- A change that breaks a test of another file is found on main, not before the merge.
- A project's cloud threads and a session with several repositories run no hook of `.claude/settings.json`. The plugin in `tools/test-guard-plugin`, added to the owner's claude.ai account, runs the guard there.
