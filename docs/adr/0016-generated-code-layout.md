# 0016. One generated file per packet and per type

Status: accepted

## Context

The owner asked for short, decomposed, nested Rust files. The play state alone has over 200 packets.

## Decision

`cargo xtask codegen` writes `generated/<state>/<direction>/<packet>.rs` for each packet, `generated/types/<type>.rs` for each shared type, and a `mod.rs` per directory. Each direction's `mod.rs` holds the `Any` enum (decode by ID, encode, strategy); `generated/<state>/mod.rs` re-exports it as `Clientbound` and `Serverbound`.

## Consequences

Diffs of a schema change touch only the files of the packets that changed. Generated files are exempt from the 250-line limit, but stay small anyway except the `Any` enums.
