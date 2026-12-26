# 0222. Fewer crates: a crate needs a reason that a module cannot meet

Status: accepted

## Context

The workspace grew to 33 crates, because [ADR 0002](0002-workspace-layout.md) gave each purpose a crate and each milestone added some ([0102](0102-the-anvil-crate-and-the-region-write-order.md), [0103](0103-the-vanilla-generator-crate-and-java-exact-maths.md), [i1767.2](i1767.2-the-new-crates-of-the-overworld-milestone.md), [0170](0170-the-loot-crate-and-its-item-stack.md), [0175](0175-the-redstone-engine-is-a-crate-on-a-host-trait.md), [0180](0180-the-orewyn-progress-crate.md), [0185](0185-the-world-rules-crate.md), [0198](0198-collision-shapes-and-vanilla-physics.md), [0208](0208-the-block-behaviour-contract.md)). Many of them are small, have one user and share their forbidden dependencies with their neighbours, so the boundary bought nothing that a module does not give. Each cost a manifest, a README, a layering rule and a row in every lock file.

The owner asked whether everything could become one `orewyn` crate. It cannot: `orewyn-sdk`, `orewyn-kit`, `orewyn-guest` and `orewyn-world` build for WebAssembly without `std`, `orewyn-sdk-macros` is a proc-macro, the tools (`cargo-orewyn`, `orewyn-witgen`, `orewyn-bench`, `orewyn-testclient`, `orewyn-sdk-test`, `xtask`) must not link the instance or Wasmtime, and the rules "only the edge knows Java packets" ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)) and "the kernel never reaches Wasmtime" are checked on the crate graph.

## Decision

A crate needs one of these reasons: another compile target, a proc-macro, a binary, generated code that is slow to compile, or a user that must not link the rest. Everything else is a module.

Eleven crates become modules of three:

| Was | Is now |
|---|---|
| `orewyn-auth` | `orewyn::net::auth` |
| `orewyn-anvil` | `orewyn::storage::anvil` |
| `orewyn-upgrade` | `orewyn::storage::upgrade` |
| `orewyn-vanilla-gen` | `orewyn::vanilla::worldgen` |
| `orewyn-light` | `orewyn::vanilla::light` |
| `orewyn-blocks` | `orewyn::vanilla::blocks` |
| `orewyn-physics` | `orewyn::vanilla::physics` |
| `orewyn-redstone` | `orewyn::vanilla::redstone` |
| `orewyn-loot` | `orewyn::vanilla::loot` |
| `orewyn-rules` | `orewyn::vanilla::rules` |
| `orewyn-progress` | `orewyn::vanilla::progress` |

- `orewyn-vanilla` is new. It holds the first-party vanilla providers, depends on `orewyn-world` only, and may not reach the protocol, the network, the storage formats, the kernel, the plugin model or Wasmtime. That is the union of what its parts were forbidden.
- The boundaries that were crate edges stay checked. `crates/orewyn/src/bin/xtask/layering/rules.rs` lists, for each module that was a crate, the sibling modules it may name under `crate::`, and `cargo xtask check` reads the source for them. In `orewyn-vanilla` only `blocks`, `loot` and `rules` use another module, `worldgen`. In `orewyn-storage`, `anvil` and `upgrade` use nothing else of the crate. In `orewyn-net`, no other module uses `auth` and `auth` uses none of them.
- Integration tests of `orewyn-vanilla` are one binary for each module, `tests/<module>/main.rs`. Those of Anvil are `crates/orewyn/tests/storage/anvil_*.rs`.
- This replaces the crate of each ADR named above with a module. Their other decisions stand.

## Consequences

- 23 crates instead of 33, and 14 crate layering rules instead of 19, with the module rules next to them.
- `orewyn-storage` now depends on `orewyn-vanilla`, because Anvil saves the world rules, so it compiles after the generator.
- The module check reads text: it sees `crate::name` and, in the root file of a module, `super::name`. A longer chain of `super` is not followed.
- `orewyn-loot` and `orewyn-rules` still reach into `worldgen` for the Java random sources. Moving those to a module of their own is a later step.
- A pull request that was open at the merge must move the files it adds: `crates/orewyn/src/vanilla-gen/src/x` is `crates/orewyn/src/vanilla/worldgen/x`, and `crate::` inside the generator is `crate::worldgen::`.
