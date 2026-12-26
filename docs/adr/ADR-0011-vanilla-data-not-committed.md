# ADR-0011. Do not commit vanilla data

## Context

The repository holds no Mojang data.

## Decision

- Git tracks nothing under `data/vanilla/`; `.gitignore` excludes the whole folder ([ADR-0238](ADR-0238-nothing-under-data-vanilla-is-tracked.md)).
- `cargo xtask extract-data` downloads the official server jar from Mojang, checks its SHA-1, runs the data generator and writes `data/vanilla/<version>/`. It needs Java 25 or newer and network access.
- The build needs no vanilla data. The instance reads `data/vanilla/<version>/` at start and refuses to start, naming the command to run, if the data is missing. Tests that need the data fail with the same message.
- Captured vanilla traffic is recorded locally by `cargo xtask capture` and is not committed.

## Consequences

A fresh checkout needs the extraction before the instance runs or the full test suite passes, and it depends on Mojang's download servers. `.cache/` keeps the jar between runs.
