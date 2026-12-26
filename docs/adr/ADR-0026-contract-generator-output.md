# ADR-0026. Generate contract code from WIT

## Context

A native provider and a WebAssembly one must look the same to a caller, and Wasmtime's `bindgen!` gives no trait that a native crate can implement.

## Decision

`cargo xtask contracts` reads `wit/` and writes two committed trees; `cargo xtask check` runs it with `--check`. The generator is `orewyn::tools::witgen`, which depends on no runtime and also serves `cargo orewyn build`, so the same rules apply to a plugin's own WIT.

For each contract (an interface with functions and an `orewyn:contract exclusive|shared|host` line in its doc comment) it writes a Rust trait whose methods return `Result<T, ContractError>`, a guard that checks every handle argument before the provider sees it, an adapter for dynamic calls, a proxy that makes a dynamic provider a typed trait object, and the registry functions `provide`, `provide_dynamic`, `get` and `get_all`. For each world of `orewyn:plugin` it writes the guest bindings; one build compiles one world, because two worlds define the same macros.

The generator enforces:

- Every function returns `result<_, string>` or `result<T, string>`.
- Arguments use host handles. A parameter named `id`, `entity` or `*-id` is refused unless its type is a `*-handle` record of `host:types`.
- Contract functions use `bool`, `u8` to `u64`, `s32`, `s64`, `string`, `list<u8>` and handles. Only host contracts also use `f32`, `f64`, records, tuples and options.
- A contract has a package version.

## Consequences

A change to the types that contracts carry is made in the generator, not in hand-written glue.
