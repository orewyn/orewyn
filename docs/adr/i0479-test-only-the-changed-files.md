# i0479. A change runs only the tests of its files

Status: accepted (changes [ADR 0360](0360-check-what-changed-and-watch-main.md))

## Context

[ADR 0360](0360-check-what-changed-and-watch-main.md) selects tests by crate: every changed crate and every crate that depends on it, and every crate for a path no rule knows. A change to a low crate or to `Cargo.lock` therefore ran most of the workspace, more than ten minutes. The owner asked, many times, that only the tests of the changed files run.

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

- The codegen and contracts checks, which take tens of seconds, run only after a change to their inputs, output or generator. The guest bindings are marked `rustfmt::skip`: their generator formats them, and formatting them again took half a minute in each commit and after each edit of an agent session.
- A change that breaks a test of another file is found by the full check on main, not before the merge. A behaviour change carries its integration test, which its own run includes.
- A project's cloud threads run no hook of `.claude/settings.json`, and a session with several repositories none either. The plugin in [`tools/test-guard-plugin`](../../tools/test-guard-plugin/README.md), added to the owner's claude.ai account, runs the guard there. Without it, the default command and `OREWYN_FULL_CHECK` hold the rule.
