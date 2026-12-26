# ADR-0013. Check with one command and git hooks

## Context

Deterministic checks are better than written rules.

## Decision

- `cargo xtask check` is the one command that runs the checks: formatting, clippy with warnings denied, generated code and reference docs, the file-length limit and the tests.
- `.githooks/pre-commit` runs it over what changed, without tests. `.githooks/commit-msg` runs `cargo xtask commit-msg`, which requires a conventional commit subject and refuses a `fix` commit that changes no test.
- `cargo xtask install-hooks` sets `core.hooksPath` to `.githooks`.
- Hand-written Rust files have at most 250 lines, and clippy limits a function to 80 lines. Generated code is exempt.
- Fuzz runs, `cargo deny`, cargo mutants and coverage are run by hand.

## Consequences

A developer who skips the hooks (`--no-verify`) skips the checks.
