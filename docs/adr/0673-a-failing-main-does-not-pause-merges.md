# 0673. A failing main does not pause merges

Status: accepted (changes [ADR 0360](0360-check-what-changed-and-watch-main.md) and [ADR 0621](0621-no-tests-before-a-push.md))

## Context

[ADR 0360](0360-check-what-changed-and-watch-main.md) paused merges while the full check failed on main. Since [ADR 0621](0621-no-tests-before-a-push.md) no test runs before a merge, so main is red often, and each pause stopped every other thread. The owner asked not to pause merges, and to fix main as a follow-up.

## Decision

- `cargo xtask merge` does not look at the state of main. It still squash merges and refuses an ADR number that main already uses.
- `cargo xtask main`, and the labels `main-broken` and `fixes-main`, are removed.
- The thread that watches main opens a Bug issue for a failure, and another thread fixes it.

## Consequences

- No thread waits for a fix.
- A fix lands on a main that has moved, so more failures can arrive before it does. The next full check finds them.
