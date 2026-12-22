# 0147. Hooks install themselves; fast check on commit, full check on push

Status: accepted (changes [ADR 0014](0014-pre-commit-checks-instead-of-ci.md))

## Context

[ADR 0014](0014-pre-commit-checks-instead-of-ci.md) put every check into a pre-commit hook instead of CI. Two facts weakened it:

- A fresh clone does not use `.githooks/` until someone runs `cargo xtask install-hooks`. Agent sessions start from a fresh clone, so their commits were not checked at all; a `style: cargo fmt` commit on main shows it.
- The full check takes about 20 minutes on four cores, and needs `data/vanilla/` and so Java 25. That is too slow for each commit, which pushes people to skip it.

## Decision

- `pre-commit` runs `cargo xtask check --fast`: format, clippy, generated code, docs, skills, file length, layering and coding standards. About two minutes with a warm build.
- `pre-push` runs the full `cargo xtask check`: the fast checks, then the plugins, tests, templates, skill examples and the bench gate.
- `commit-msg` is unchanged.
- The hooks install themselves: every `cargo xtask check` sets `core.hooksPath` to `.githooks` when it is not set, and a `SessionStart` hook in `.claude/settings.json` does the same for each agent session. `cargo xtask install-hooks` stays.
- The full check stops at once with the remedy when `data/vanilla/<version>/` is missing, instead of failing in single tests after a long build.

## Consequences

- A commit can hold code that fails a test; a push cannot. "Each commit passes `cargo xtask check`" becomes "each push passes it, each commit passes `--fast`".
- A session that pushes needs the vanilla data: `cargo xtask extract-data`, with Java 25 or newer.
- `--no-verify` still skips a hook. There is no server-side gate until CI returns.
