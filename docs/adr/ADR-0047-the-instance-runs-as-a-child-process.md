# ADR-0047. Benchmark the instance as a child process

## Context

Running the swarm and the instance in one process would count the swarm's CPU time and memory as the instance's.

## Decision

- The runner starts the real `orewyn` binary as a child process, built with the `metrics` feature and the `bench` profile (the gate uses the `gate` profile, [ADR-0191](ADR-0191-the-gate-measures-a-lighter-build.md)), with a generated config on a free port.
- The operating system reports the child's CPU time and peak resident memory.
- The instance writes tick durations and counters to `--metrics-out <file>`, one JSON line each second.
- The runner stops the instance with SIGTERM and checks that it exits with status 0.
- Tests of the swarm API may use an instance in the test process; its numbers are not benchmark results.

## Consequences

A run needs a built binary, and the swarm needs spare cores for large sizes.
