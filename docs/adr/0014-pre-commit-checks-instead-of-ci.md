# 0014. Pre-commit checks instead of GitHub CI

Status: accepted, changed by [ADR 0147](0147-hooks-install-themselves.md): the full check runs before a push, the fast one before a commit; GitHub Actions checks pull requests since [ADR i1765](i1765-github-actions-check-pull-requests.md) (changes the protocol and status milestone prompt, which asked for GitHub Actions on Linux, macOS and Windows)

## Context

The owner asked not to use GitHub CI for now, and to prefer deterministic checks over written rules.

## Decision

- `cargo xtask check` runs every check a commit must pass: `cargo fmt --check`, `cargo clippy --all-targets --all-features -D warnings`, `cargo xtask codegen --check`, `cargo xtask docs --check`, the file-length limit, and `cargo test`.
- `.githooks/pre-commit` runs `cargo xtask check`. `.githooks/commit-msg` runs `cargo xtask commit-msg`, which requires a conventional commit subject and refuses a `fix` commit that changes no test.
- `cargo xtask install-hooks` sets `core.hooksPath` to `.githooks`.
- Hand-written Rust files have at most 250 lines; clippy's `too_many_lines` limit is 80 lines per function. Generated code is exempt.
- Fuzz smoke runs, `cargo deny`, cargo mutants and coverage are run by hand for now (commands in AGENTS.md).

## Consequences

Checks run before each commit on the developer's machine, on whatever platform it is. There is no Linux, macOS and Windows matrix until CI returns. A developer who skips the hooks (`--no-verify`) skips the checks.
