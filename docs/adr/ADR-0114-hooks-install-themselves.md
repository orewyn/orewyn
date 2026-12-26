# ADR-0114. Git hooks install themselves

## Context

A fresh clone does not use `.githooks/` until something installs it, so agent sessions committed unchecked.

## Decision

- Every `cargo xtask check` sets `core.hooksPath` to `.githooks` when it is not set, and a `SessionStart` hook in `.claude/settings.json` does the same for each agent session. `cargo xtask install-hooks` does it by hand.
- What the hooks run is [ADR-0227](ADR-0227-no-tests-before-a-push.md)'s rule.
- The full check stops at once with the remedy when `data/vanilla/<version>/` is missing.

## Consequences

`--no-verify` skips a hook.
