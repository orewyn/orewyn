# ADR-0015. Generate one file for each packet and type

## Context

Rust files stay short and nested, and the play state alone has over 200 packets.

## Decision

`cargo xtask codegen` writes `generated/<state>/<direction>/<packet>.rs` for each packet, `generated/types/<type>.rs` for each shared type, and a `mod.rs` per directory. Each direction's `mod.rs` holds the `Any` enum (decode by ID, encode, strategy), and `generated/<state>/mod.rs` re-exports it as `Clientbound` and `Serverbound`.

## Consequences

A schema change touches only the files of the packets that changed. Generated files are exempt from the 250-line limit.
