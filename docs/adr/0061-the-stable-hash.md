# 0061. The stable hash

Status: accepted

## Context

Digests of outputs and schedules must be equal between runs, machines and Rust versions. `std`'s `DefaultHasher` promises none of that.

## Decision

FNV-1a, 64 bits, over a defined byte encoding of the value. It is in `orewyn-model` (`StableHasher`) so that the kernel and the benchmark tool use one algorithm. `ponytail:` not cryptographic and not collision resistant against an attacker; the digests detect accidents. Upgrade path: BLAKE3.

## Consequences

A digest never changes unless the encoding changes, and then the replay format version changes.
