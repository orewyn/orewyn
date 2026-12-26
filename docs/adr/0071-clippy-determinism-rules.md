# 0071. Clippy enforces the determinism rules of the kernel and the host

Status: accepted

## Context

A parallel tick is deterministic only if no code iterates a hash map in simulation code and no code starts a thread outside the pool. A rule in prose is forgotten; a lint is not.

## Decision

- `orewyn-kernel` and `orewyn-host` have their own `clippy.toml` (clippy reads one file per crate; each keeps the root rules and adds its own). They list `HashMap` and `HashSet` in `disallowed-types`, and `std::thread::spawn` and `std::thread::Builder::spawn` in `disallowed-methods`, next to the clock rules of [ADR 0059](0059-the-replay-boundary-at-the-kernels-input.md).
- The one allowed use is `orewyn::kernel::spawn_thread` in the module `tick::pool`, with an `#[allow]` that names this ADR. The kernel thread, the pool, the inspector writer, the replay writer and the epoch thread of the host start through it.
- The lints run in `cargo xtask check` through the clippy step. The determinism test (one short swarm scenario at 1 and 4 workers) also runs there, as a test of `orewyn`.
- A non-simulation use of a hash map needs an `#[allow]` with a comment that gives the reason. There is none at the parallel regions milestone.

## Consequences

A new thread or hash map in the kernel or the host fails the commit check with the reason. The lints cover those two crates; the edge, the net crate and the bench tool use their own threads and tasks, and are not part of the simulation.
