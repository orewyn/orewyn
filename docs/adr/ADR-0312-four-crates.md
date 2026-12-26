# ADR-0312. Three crates and a macros crate

## Context

A crate is a cost, and Cargo features can keep a user from linking what it does not need.

## Decision

The workspace has four crates.

| Crate | What it holds | Why it cannot be a module |
|---|---|---|
| `orewyn` | The instance, every library it uses and the developer tools, with the binaries `orewyn`, `orewyn-bench`, `cargo-orewyn` and `xtask` | |
| `orewyn-sdk` | What a plugin links (`use orewyn::prelude::*`), and behind the feature `test` the harness | It builds for WebAssembly without `std` |
| `orewyn-shared` | What the instance and a plugin both compile, such as the chunk model (`world`) and the guest bindings (`guest`) | The SDK must not link the instance |
| `orewyn-macros` | The attributes of the SDK | A proc-macro is its own compile target |

- A crate needs one of these reasons: another compile target, a proc-macro, or a user that must not link the rest and cannot be kept from it by a feature. A new binary is a binary of `orewyn`.
- Features select what a binary links: `instance` and `java` (the defaults), `net`, `testclient`, `bench`, `harness`, `witgen`, `cargo-orewyn`, `xtask`, `metrics` and `proptest`. The tools never build the instance or Wasmtime.
- Libraries are modules of `orewyn`, nested by topic.
- Crates that are only for tests live under `test/`.
- Boundaries between modules are rules in `crates/orewyn/src/bin/xtask/layering/rules.rs`, which `cargo xtask check` reads the source for. Among them: only the edge knows Java packets ([ADR-0005](ADR-0005-one-protocol-variant-behind-the-edge.md)), only `plugin::host` uses Wasmtime, and the kernel and the host stay deterministic.
- A plugin turns the harness feature of the SDK on in its dev-dependencies only, which `cargo xtask check` enforces for the test plugins and templates.

## Consequences

- One manifest holds the dependencies of the instance and the tools. A dependency that only one of them needs is optional and named in its feature.
- A change to any module of `orewyn` recompiles the whole crate.
- The module check reads text, so it follows `crate::name` and `super::name`, not a path built by a macro.
