# ADR-0030. Handles are records and test plugins are no_std

## Context

Plugins refer to players and worlds by opaque handles that the host checks. WIT resources would need a resource table in each store and more generated host code, and `std` on `wasm32-wasip2` pulls in WASI imports.

## Decision

- A handle is a record of `slot: u32` and `generation: u32` in `host:types/handles`. The kernel's handle table issues and checks them and reuses a slot with a new generation. The guard of each contract checks every handle argument before a provider sees it.
- `ponytail:` records are copyable, so a plugin can keep a handle after its target is gone; the check then fails with `invalid handle`. Upgrade path: WIT resources.
- Test plugins are `no_std`, with the allocator, panic handler and `cabi_realloc` of the `runtime` feature of the guest bindings. They import no WASI, so a component can only call what its manifest names.

## Consequences

A column of handles in a query result is eight bytes for each row.
