# ADR-0700. A test applies no reload budget

## Context

A reload of a package with more than 20 plugins took over 49 ms in a debug host, and the harness failed the test by time ([#2134](https://github.com/orewyn/orewyn/issues/2134)). The highest [budget](ADR-0066-rollback-and-the-reload-budget.md) that the config allows is under one tick. A test asserts what players see, and how long a reload takes depends on the machine and the build.

## Decision

`orewyn::test` runs its instance with no reload budget, as a [replay](ADR-0067-reload-in-replay.md) does. It sets this after the config is read, so the range of `plugin-reload.budget-ms` stays. Each hook call keeps its deadlines.

## Consequences

A test does not tell an author that a package is too slow to reload on an instance. There, the reload is rolled back and the log names the slowest step.
