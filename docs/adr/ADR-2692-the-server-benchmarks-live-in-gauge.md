# ADR-2692. The server benchmarks live in gauge

## Context

[gauge](https://github.com/orewyn/gauge) benchmarks a running server, orewyn and vanilla among them, so a second benchmark tool inside orewyn is one more to keep.

## Decision

- orewyn has no benchmark of a running instance: no benchmark tool, scenarios, growth curves, gate, baselines or comparison with the vanilla server. Load tests use gauge, and no check or merge depends on them.
- The criterion benchmarks and the tests that gate memory and allocations stay.
- The simulated players stay as test support, `orewyn::tools::swarm`, with behaviours as data and a schedule that is a pure function of the load and the player's index. It knows Java packets only through `orewyn-testclient`.
- `--metrics-out`, the step times and the `metrics` feature stay.
- This replaces [ADR-0047](ADR-0047-the-instance-runs-as-a-child-process.md), [ADR-0049](ADR-0049-curve-fitting-and-classes.md), [ADR-0050](ADR-0050-baselines-on-the-machine.md), [ADR-0051](ADR-0051-the-bench-gate-in-the-commit-checks.md), [ADR-0141](ADR-0141-comparing-with-the-vanilla-server.md), [ADR-0191](ADR-0191-the-gate-measures-a-lighter-build.md) and [ADR-0202](ADR-0202-the-world-save-scenario.md), and what [ADR-0046](ADR-0046-the-orewyn-bench-crate-layout.md), [ADR-0048](ADR-0048-scenario-and-behaviour-format.md), [ADR-0208](ADR-0208-performance-does-not-block-merges.md) and [ADR-0579](ADR-0579-speedup-per-core-is-measured-per-step.md) say about the tool, its scenarios and its commands.

## Consequences

- The goal that orewyn is at least 2x as efficient as the Java server, striving for 5x, holds. Nothing in this repository measures it.
- Growth curves and the speedup on more cores are not measured until gauge does it.
