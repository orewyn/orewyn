# ADR-0481. The harness takes the data folder from the environment

## Context

A run of the test harness needs the vanilla data, which is not in git ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)), and Cargo's checkout of a git dependency has none.

## Decision

- The harness reads `OREWYN_DATA_DIR`. Without it, it takes `data/vanilla` beside its sources.
- `cargo orewyn test` passes on the author's `OREWYN_DATA_DIR`, made absolute. Without one, and when the SDK's checkout has no data, it names the data of the checkout that built `cargo-orewyn`.

## Consequences

Plain `cargo test` with a git dependency, or a `cargo-orewyn` installed with `cargo install --git`, needs `OREWYN_DATA_DIR`. Data of another Minecraft version fails the start of the instance, which names the missing file.
