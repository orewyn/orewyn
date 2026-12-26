# 0054. The instance runs as a child process

Status: accepted

## Context

A benchmark that runs the swarm and the instance in one process measures both. CPU time and memory of the swarm would count as the instance's.

## Decision

- The runner starts the real `orewyn` binary as a child process, built with `cargo build --profile bench -p orewyn --features metrics` (for the gate `--profile gate`, [ADR 0285](0285-the-gate-measures-a-lighter-build.md)), with a generated config on a free port.
- The operating system reports the CPU time and the peak resident memory of the child (`sysinfo`).
- The instance writes tick durations and counters with `--metrics-out <file>`, one JSON line each second ([ADR 0062](0062-metrics-feature-and-counting-allocator.md)). `ponytail:` a file, not an endpoint; the operations milestone adds the metrics endpoint and this flag reads from it.
- The runner stops the instance with SIGTERM and checks that it exits with status 0.
- Tests of the swarm API may also use an instance in the test process (`orewyn::Instance`); the numbers of such a run are not benchmark results.

## Consequences

Numbers are the instance's alone. A run needs a built binary, and the first run builds it. The swarm keeps its own cores, so the machine needs spare cores for large sizes.
