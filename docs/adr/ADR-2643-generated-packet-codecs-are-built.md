# ADR-2643. The packet codecs are built, not committed

## Context

The codecs of `orewyn-protocol` and the version constants of `orewyn-model` were committed. They are a function of `schema/java/` and the generator alone, as the contract code of [ADR-2599](ADR-2599-generated-contract-code-is-built.md) is, and they conflicted in the same way.

## Decision

Nothing that is generated from `schema/java/` is committed. The generator is the crate `orewyn-codegen`. The build scripts of `orewyn-protocol` and `orewyn-model` run it into `OUT_DIR`. `cargo xtask codegen` checks the schema, also against the vanilla packets report.

## Consequences

The generated text is in no diff and no search of the source. It is in the build folder. A schema that breaks a rule fails the build.
