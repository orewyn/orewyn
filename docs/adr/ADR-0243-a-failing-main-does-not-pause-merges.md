# ADR-0243. A failing main does not pause merges

## Context

No test runs before a merge, so main fails often, and pausing merges would stop every thread.

## Decision

- `cargo xtask merge` does not look at the state of main. It squash merges, and refuses an ADR number that main already uses.
- The thread that watches main opens a Bug issue for a failure, and another thread fixes it.

## Consequences

No thread waits for a fix. More failures can arrive before a fix lands; the next full check finds them.
