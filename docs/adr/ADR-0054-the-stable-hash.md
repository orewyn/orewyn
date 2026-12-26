# ADR-0054. Hash digests with FNV-1a

## Context

Digests of outputs and schedules must be equal between runs, machines and Rust versions, which `DefaultHasher` does not promise.

## Decision

`StableHasher` in `orewyn::model` is 64-bit FNV-1a over a defined byte encoding, used by the kernel and the benchmark tool.

`ponytail:` not collision resistant against an attacker; the digests detect accidents. Upgrade path: BLAKE3.

## Consequences

A digest changes only when the encoding changes, and then the replay format version changes.
