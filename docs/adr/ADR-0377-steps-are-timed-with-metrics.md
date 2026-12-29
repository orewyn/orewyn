# ADR-0377. The steps of a tick are timed only with the `metrics` feature

## Context

A developer needs the time of each step of a tick ([issue 377](https://github.com/orewyn/orewyn/issues/377)). The kernel timed some steps in every build, and the tool that was to report them, `orewyn-bench`, is gone.

## Decision

The `metrics` feature of `orewyn-kernel`, which the feature of the same name of `orewyn` turns on, times every step that `run_tick` calls, and splits the block ticks. Without it no clock is read for a step and `steps_ns` of `--metrics-out` is empty. The `load` benchmark, which needs the feature, reports the median of each step.

## Consequences

A release without the feature cannot say where its tick time goes: build one with `--features metrics`. A metrics endpoint for admins ([issue 284](https://github.com/orewyn/orewyn/issues/284)) can read the same numbers later.
