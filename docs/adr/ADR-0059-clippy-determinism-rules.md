# ADR-0059. Check the determinism rules mechanically

## Context

A tick must give the same output every time it is replayed, and a rule in prose is forgotten.

## Decision

- The root `clippy.toml` disallows `HashMap` and `HashSet`, whose iteration order differs between runs.
- `cargo xtask check` refuses `Instant::now`, `SystemTime::now`, `RandomState::new`, `thread::spawn` and `thread::Builder::new` in the kernel and `plugin::host`.
- An exception needs an `#[allow(clippy::disallowed_methods, reason = "...")]`. Threads start through `spawn_thread` in `kernel::tick::pool`.

## Consequences

The thread and clock rules cover the kernel and the host only; the edge and the tools are not part of the simulation.
