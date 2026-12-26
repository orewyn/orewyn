# ADR-0003. The packet schema is the single source of truth

## Context

The Java protocol has hundreds of packets and changes with each release, and hand-written codecs drift and hide bugs.

## Decision

Every packet is described once in `schema/java/`. `cargo xtask codegen` generates the Rust types, encoders, decoders, ID lookup tables and proptest strategies into `crates/orewyn/src/protocol/generated/`. The generated code is committed, and a check fails when regenerating it gives any difference. No packet codec is written by hand.

Each schema entry carries a protocol version range, which is required.

## Consequences

A protocol change is a schema change plus a regeneration. The generator must support every field type the protocol uses.
