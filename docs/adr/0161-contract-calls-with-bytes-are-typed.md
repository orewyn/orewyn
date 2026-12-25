# 0161. Contract calls that carry bytes use static types

Status: superseded by i0337

## Context

The host calls a plugin's contract functions through Wasmtime's dynamic API, where each value is a `Val`. A `list<u8>` is then one `Val` for each byte, so the bytes of a chunk grow to most of a megabyte and are copied one at a time. This was the largest cost of generation by a WebAssembly plugin outside the generator itself.

## Decision

`orewyn-host` calls a function through a static signature (`Func::typed`) when its arguments have one of the shapes that carry bytes: the engine contracts for generation, lighting, storage and upgrade, and the region hooks (`byte_calls.rs`). Wasmtime checks the signature against the component at the call. Any other shape, and any function that does not match, goes the dynamic way with the same result.

The calls that a plugin makes to the host work the same way ([ADR 0460](https://github.com/orewyn/assay/blob/main/docs/adr/0460-predictive-movement-checks.md) needed it): the functions of `host:blocks/read` and `host:blocks/write` that carry bytes are linked with `func_wrap` (`host_bytes.rs`), the others with dynamic values.

## Consequences

The bytes move in one copy each way. A new contract with a `list<u8>` works without a change to the host, only slower, until its shape is added. Upgrade path: `orewyn-witgen` generates the typed calls from the WIT, as it does for the adapters.
