# 0004. The packet schema is the single source of truth

Status: accepted

## Context

The Java protocol has hundreds of packets and changes with each release. Hand-written codecs drift and hide bugs.

## Decision

Every packet is described once in `schema/java/`. `cargo xtask codegen` generates the Rust types, encoders, decoders, ID lookup tables and proptest strategies into `crates/orewyn/src/protocol/generated/`. The generated code is committed. CI regenerates it and fails on any difference. No packet codec is written by hand.

Each schema entry carries a protocol version range. In the protocol and status milestone every range covers one version, but the field is required, so later versions add data, not code.

## Consequences

A protocol change is a schema change plus a regeneration. The generator must support every field type the protocol uses, including item stacks with all data components.
