# ADR-0579. Speedup per core is measured for each step

## Context

Work that grows with players, mobs, worlds or plugins should run on all cores. Growth curves say how cost grows with a stressor, not what more cores buy.

## Decision

The kernel always adds up the time of each step of a tick in `StepTimes`, and `--metrics-out` writes the sums. A scenario with `speedup = true` reads its sizes as worker counts (0 is all cores) and prints, for each step, the speedup over the fewest workers and the share that stays on one thread, from the Karp-Flatt metric `(1/S - 1/p) / (1 - 1/p)`. It has no entry in `bench/curves.toml` and the gate does not run it.

## Consequences

The share that stays on one thread comes from wall times, so it includes the cost of handing work out and is noisy for steps of a few microseconds, which are printed as `-`. Cores are set through `tick.workers`, not by pinning the process, so the swarm and the threads beside the ticks share the machine.
