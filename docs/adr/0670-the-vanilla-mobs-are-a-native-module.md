# 0670. The vanilla mobs and their shared behaviours are a native module

Status: accepted, to be superseded by [ADR i1525](i1525-orewyn-is-only-the-core.md) when the mobs leave this repository

## Context

Breeding, growth, taming, following, panic, leashing and anger are used by most of the vanilla mobs. The [passive mobs milestone](../milestones/passive-mobs.md) prompt asked for one library crate for them, linked by mob plugins that come from one WebAssembly file. The workspace is limited to four crates (#313) and `plugins/` goes away (#317), so neither that library nor the mob plugins have a crate to live in.

The owner decided on 2026-12-23 that the mobs live in a module under the vanilla module of `orewyn`, not in a crate or a repository of their own.

## Decision

- The vanilla mobs are the module `mobs` of the vanilla module: `crates/orewyn/src/vanilla/mobs` after #313, `crates/orewyn/src/vanilla/mobs` before it. Each mob is one small module in it.
- The shared behaviours are its submodule `behaviour`, with one module for each behaviour and a documented API. A mob uses `behaviour`; `behaviour` never names a mob, and what differs between mobs is a parameter.
- The mobs are therefore native code, like `vanilla:blocks` and `vanilla:redstone`, and not WebAssembly extensions. Each keeps its ID `vanilla:mobs/<name>`, and the toggles of `vanilla:mobs` and of each child work as before.
- The vanilla module still knows neither the kernel nor the plugin host. The mobs reach the world and the mob engine through a trait that the host side implements, as redstone does ([ADR 0175](0175-the-redstone-engine-is-a-crate-on-a-host-trait.md)), and are routed by entity type as block behaviour is by block ([ADR 0208](0208-the-block-behaviour-contract.md)).
- `orewyn::mobs` of the SDK stays: third-party mobs are WebAssembly extensions on the same engine.
- `cargo xtask check` holds both borders with the module rules of `crates/orewyn/src/bin/xtask/layering`. The issue that builds the behaviours (#212) adds the rows.

## Consequences

- No new crate, no copy of a plugin's memory for each mob ID and region, and no call into WebAssembly for a vanilla mob.
- A change to a vanilla mob needs a new build and a restart; it cannot be hot reloaded, and a panic in one is not isolated as a trap in a plugin is.
- The vanilla mobs no longer prove that `orewyn::mobs` is enough to write a mob. The example mob of the mob AI milestone and its tests have to.
- The measurement of the mob AI milestone, a goal selector in WebAssembly against a native service, now decides only how third-party mobs run.
- A third-party plugin cannot use the shared behaviours. When one needs them, they are offered through `orewyn::mobs`.
