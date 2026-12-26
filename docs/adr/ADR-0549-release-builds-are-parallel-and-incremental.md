# ADR-0549. Release builds are parallel and incremental

## Context

The `orewyn` crate is almost all of the code, and one codegen unit compiles it largely on one core. Splitting the crate, a shared compiler cache and dropping link-time optimisation (slower terrain generation) are ruled out.

## Decision

The release profile uses 16 codegen units and incremental compilation, and keeps thin link-time optimisation. The `bench` and `gate` profiles inherit both.

## Consequences

`target/release` holds an incremental cache of a few GB.
