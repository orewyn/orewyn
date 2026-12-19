# 0019. Flag bytes in the schema

Status: accepted

## Context

Some vanilla codecs write one byte of bits and then the optional parts that those bits mark: a command tree node (redirect, literal, argument, custom suggestions), number bounds (min, max) and entity argument options. `option(T)` writes a boolean per value, so it cannot express this, and a codec written by hand is not allowed (ADR 0004).

## Decision

Add three type forms to the schema grammar: `flags`, `flag(MASK)` and `if_flag(T, MASK)`. A `flags` field is a byte with no Rust field; encoding computes it from the `flag` booleans and the `if_flag` options after it. Decoding reads the byte, then reads each `if_flag` value whose bits are set.

Union variants cannot hold `flags` yet; a variant that needs it refers to a struct.

## Consequences

- Encoding can never write a byte that does not match the fields, so every value round-trips.
- Bits that no field names are dropped when decoding. Vanilla ignores them too.
- A command node with both the literal and the argument bit decodes both, where vanilla reads neither. Only a broken server sends this, and only the test client decodes clientbound packets.
