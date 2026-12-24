# i0313. Three crates and a macros crate

Status: accepted

## Context

[ADR 0222](0222-fewer-crates.md) folded eleven crates into modules and left 23, because it took "a user that must not link the rest" and "generated code that is slow to compile" as reasons for a crate. The owner asked for at most `orewyn`, `orewyn-sdk` and `orewyn-shared`, plus a macros crate. Cargo features can keep a user from linking what it does not need, so those two reasons no longer need a crate.

## Decision

The workspace has four crates.

| Crate | What it holds | Why it cannot be a module |
|---|---|---|
| `orewyn` | The instance, every library it uses and the developer tools, with the binaries `orewyn`, `orewyn-bench`, `cargo-orewyn` and `xtask` | |
| `orewyn-sdk` | What a plugin links (`use orewyn::prelude::*`), and behind the feature `test` the harness | It builds for WebAssembly without `std` |
| `orewyn-shared` | What the instance and a plugin both compile: the chunk model (`world`) and the guest bindings (`guest`) | The SDK must not link the instance |
| `orewyn-macros` | The attributes of the SDK | A proc-macro is its own compile target |

- A crate needs one of these reasons: another compile target, a proc-macro, or a user that must not link the rest and cannot be kept from it by a feature. A new binary is a binary of `orewyn`.
- Features select what a binary links: `instance` (the default), `net`, `testclient`, `bench`, `harness`, `witgen`, `cargo-orewyn`, `xtask`, `metrics` and `proptest`. So the tools never build the instance or Wasmtime.
- Former crates are modules of `orewyn` with the same name, nested by topic: `protocol`, `net` (with `auth` and `link`), `edge`, `model`, `config`, `storage`, `kernel`, `vanilla`, `plugin` (with `host` and `contracts`), `instance` (the former `orewyn` library) and `tools` (`bench`, `harness`, `testclient`, `witgen`). `orewyn-world` and `orewyn-guest` are `orewyn_shared::world` and `orewyn_shared::guest`; `orewyn-sdk-macros` is `orewyn-macros`; `orewyn-sdk-test` is `orewyn::test` of the SDK.
- Crates that are only for tests live under `test/`: the test plugins in `test/plugins/`, the fuzz targets in `test/fuzz/`.
- The boundaries that were crate edges are module rules in `crates/orewyn/src/bin/xtask/layering/rules.rs`. `cargo xtask check` reads the source for them, among them that only the edge knows Java packets ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)), that only `plugin::host` uses Wasmtime and that the kernel and the host stay deterministic.
- This replaces the crate list of [ADR 0222](0222-fewer-crates.md) and of each ADR that gave something a crate of its own. Their other decisions stand.

## Consequences

- One manifest holds the dependencies of the instance and the tools. A dependency that only one of them needs is optional and named in its feature.
- A change to any module of `orewyn` recompiles the whole crate, so builds after a small change are slower than with many crates.
- The module check reads text, so it follows `crate::name` and `super::name`, and not a path built by a macro.
- The harness is a feature of the SDK. A plugin turns it on in its dev-dependencies only, which `cargo xtask check` enforces for the test plugins and templates.
- A branch that was open at the merge must move its files to the new paths.
