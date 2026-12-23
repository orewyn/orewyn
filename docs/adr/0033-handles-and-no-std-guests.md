# 0033. Handles are records, and guests are no_std

Status: accepted

## Context

The design says that plugins refer to entities by opaque handles that the host checks. WIT resources are one way. They need a resource table in each store, and every contract call that passes one needs host code that the contract generator would have to emit for both native and WebAssembly callers. Rust guests on `wasm32-wasip2` also pull in WASI imports through `std`.

## Decision

- A handle is the record `player-handle { slot: u32, generation: u32 }` in `host:types/handles`. The kernel's handle table issues them, reuses a slot with a new generation, and checks them. The generated `Guard` of each contract checks every handle argument before a provider sees it. A column of handles in a query result is eight bytes for each row.
- `ponytail:` records are copyable, so a plugin can keep a handle after its entity is gone; the check then fails with `invalid handle`. WIT resources would drop the handle at the end of the call. Upgrade path: switch to resources when the table cost is clear, in 0.0.4 with the event pipeline; the generator output for callers does not change.
- Test plugins are `no_std` with `dlmalloc`, a panic handler and `cabi_realloc` from `orewyn-guest`'s `runtime` feature. They import no WASI, so a component can only call what the manifest names.
- Contract functions use a small type set: bool, integers, string, `list<u8>` and handles, each returning `result<_, string>`. The generator refuses a parameter named like a raw entity ID that is not a handle.

## Consequences

Plugins that need `std` have no SDK yet. The SDKs in later milestones can wrap the same bindings.
