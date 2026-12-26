# i1599. Speedup per core is measured for each step

Status: accepted

## Context

Work that grows with players, mobs, worlds or plugins should run on all cores, and nothing showed how far each step of a tick is from that. The growth curves of `orewyn-bench` say how cost grows with a stressor, not what more cores buy.

## Decision

The kernel adds up the time of each step of a tick (the phases, and each step of the simulation) in `StepTimes`, always: two clock reads a step. `--metrics-out` writes the sums. A scenario with `speedup = true` reads its sizes as worker counts (0 is all cores) and prints, for each step, the speedup over the fewest workers and the share that stays on one thread, from the Karp-Flatt metric `(1/S - 1/p) / (1 - 1/p)`. It has no entry in `bench/curves.toml` and the gate does not run it.

## Consequences

A step that moves to the workers shows in `core:cores` without new instrumentation. The share that stays on one thread is derived from wall times, so it includes the cost of handing work out, and it is noisy for steps that take a few microseconds; those are printed as `-`. Cores are set through `tick.workers`, not by pinning the process, so the swarm and the threads beside the ticks share the machine.
