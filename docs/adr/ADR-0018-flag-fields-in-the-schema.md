# ADR-0018. Describe flag bytes in the schema grammar

## Context

Some vanilla codecs write a byte of bits and then the optional parts that the bits mark, which `option(T)` cannot express.

## Decision

The grammar has `flags`, `flag(MASK)` and `if_flag(T, MASK)`. A `flags` field is a byte with no Rust field: encoding computes it from the `flag` booleans and the `if_flag` options after it, and decoding reads it, then each `if_flag` value whose bits are set.

Union variants cannot hold `flags`; a variant that needs it refers to a struct.

## Consequences

- Encoding can never write a byte that does not match the fields.
- Bits that no field names are dropped when decoding, as vanilla ignores them.
- A command node with both the literal and the argument bit decodes both, where vanilla reads neither. Only a broken server sends this, and only the test client decodes clientbound packets.
