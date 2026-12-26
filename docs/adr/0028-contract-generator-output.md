# 0028. What `cargo xtask contracts` writes

Status: accepted

## Context

Wasmtime's `bindgen!` makes host traits for imports and wrappers for exports, but not a trait that a native crate can implement as a provider ([plugins](../design/plugins.md)). The registry must hold one `Arc<dyn Trait>` for each contract, and a caller must not be able to tell a native provider from a WebAssembly one.

## Decision

`cargo xtask contracts` reads `wit/` with `wit-parser` and writes two committed trees. `cargo xtask check` runs it with `--check`.

For each contract (an interface with functions and an `orewyn:contract exclusive|shared|host` line in its doc comment), in `crates/orewyn/src/plugin/contracts/generated/`:

- a Rust trait, one method for each function, returning `Result<T, ContractError>`;
- a guard that checks every handle argument before it calls the provider, so the host checks each handle for native and WebAssembly providers alike;
- an adapter that makes a typed provider answer dynamic calls (`DynContract`), which is how a WebAssembly caller reaches any provider;
- a proxy that makes a dynamic provider, such as a WebAssembly plugin, a typed trait object;
- `provide`, `provide_dynamic`, `get` and `get_all` for the registry.

For each world of `orewyn:plugin`, in `crates/orewyn-shared/src/guest/generated/`, the guest bindings. They come from `wit-bindgen-rust`, which the generator calls as a library. One build compiles one world, because the bindings of two worlds define the same macros; a plugin enables the feature of its world.

Rules that the generator enforces, so `cargo xtask check` fails on a break:

- Every function of every interface returns `result<_, string>` or `result<T, string>`.
- Arguments use host handles. A parameter that looks like a raw ID (`id`, `entity`, `*-id`) is refused unless its type is a `*-handle` record of `host:types`.
- Contract functions use these types: `bool`, `u8` to `u64`, `s32`, `s64`, `string`, `list<u8>` and handles. Records, variants and options come with the SDK (the Rust SDK milestone). The entry point types of `orewyn:plugin` use richer types because they are not contracts.
- A contract has a package version.

## Consequences

The registry looks the same to every caller. Calling a WebAssembly provider from a native caller goes through dynamic values, which costs more than a native call; the benchmark in the report shows how much. The generator, not hand-written glue, is the place to extend when contracts need more types.
