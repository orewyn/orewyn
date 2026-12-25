# i1180. The harness takes the data folder from the environment

Status: accepted

## Context

A run of the test harness needs the vanilla data, which is not in git ([ADR 0012](0012-vanilla-data-not-committed.md)). The harness looked for it beside its own sources. For a plugin that takes `orewyn-sdk` by git, the sources are in Cargo's checkout, which has none, and a test has no config of its own to name a folder.

## Decision

- The harness reads `OREWYN_DATA_DIR`. Without it, it takes `data/vanilla` beside its sources.
- `cargo orewyn test` passes on the author's `OREWYN_DATA_DIR`, made absolute. Without one, and when the SDK's checkout has no data, it names the data of the checkout that built `cargo-orewyn`.

## Consequences

A git dependency works with a `cargo-orewyn` built from a checkout that has the data. Plain `cargo test`, or a `cargo-orewyn` installed with `cargo install --git`, needs `OREWYN_DATA_DIR`. Data of another Minecraft version fails the start of the instance, which names the missing file.
