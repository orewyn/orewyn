# 0066. Use rayon behind one module

## Context

Work runs in parallel and must not change any result.

## Decision

- The pool is `rayon`, pinned to an exact version. No global pool is used.
- Threads start only through `spawn_thread` in `orewyn::kernel::tick::pool` ([ADR 0071](0071-clippy-determinism-rules.md)).
- `tick.workers = 0` means the number of available cores; `1` uses no pool ([ADR 0067](0067-the-single-worker-path.md)).
- Results of a phase are collected and applied in the order of the units, so the worker count changes only the time.
