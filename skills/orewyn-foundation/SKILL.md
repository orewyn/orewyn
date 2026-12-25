---
name: orewyn-foundation
description: Use when an orewyn plugin implements one or several engine contracts, alone or together with game logic, and when choosing one plugin ID or several for an engine and its logic.
---
Preview: this API changes before 0.7.3.

# Implement an engine contract

An engine contract is a contract that the core defines (marked `orewyn:contract engine` in the WIT of orewyn) and a foundation implements. A plugin cannot define one. 0.0.9 has two test engine contracts: `test:engine-motion/api` (exclusive, one provider) and `test:engine-collision/api` (shared, many providers). 0.1.0 adds the first real ones, for worlds: `orewyn:world-gen/api`, `orewyn:world-storage/api` and `orewyn:lighting/api` (all exclusive, routed by world). 0.1.4 adds the shared `orewyn:world-upgrade/api`, which world storage calls for data of an older `DataVersion` (`vanilla:upgrade` provides it). `orewyn:service-storage/api` is the storage of a service instance, which only the native `sqlite:storage` provides: a service instance loads no plugins, so do not write one for it. The world contracts carry chunks as bytes in the formats of the `orewyn_shared::world` crate; `test:flat` (`test/plugins/flat`) implements the first as WebAssembly; the `orewyn-generator` skill teaches it. A plugin that implements an engine contract builds with `cargo orewyn build`, which makes the bindings of the contract. A world picks its provider of each with `generator`, `storage` and `lighting` in its config.

## Steps

1. Start from the template: `cargo orewyn new physics --template foundation`.
2. Set the kind to `foundation`, or to both kinds when the plugin also has game logic.
3. List every engine contract the plugin provides under `provides`. It may provide several, and other contracts beside them.
4. Implement each with `#[orewyn::provides]`: one impl block for each contract.
5. Test it with a caller plugin, because a plugin cannot call its own contracts.

```toml manifest
[[plugin]]
id = "acme:physics"
version = "0.1.0"
kind = ["foundation", "extension"]

[plugin.provides]
"test:engine-motion/api" = "1.0"
"test:engine-collision/api" = "1.0"

[plugin.events."orewyn:status/ping"]
sets = ["motd"]
```

```rust,ignore
// skills/orewyn-foundation/examples/physics/engine/src/lib.rs
#[orewyn::provides("test:engine-motion/api@1.0")]
impl Engine {
    fn speed_of(&mut self, _who: Who) -> Result<u32, String> {
        Ok(BASE_SPEED)
    }
```

The signature is the WIT's: every function returns `result<_, string>`. A handle is the WIT type (`orewyn::world::host::types::handles::PlayerHandle`); a caller passes `player.to_wit()`.

## Rules the host enforces

- A foundation provides at least one engine contract; a plugin that provides one is a foundation. `cargo orewyn build` and the host give the same message.
- With no `worlds` setting a foundation runs in every world. Each engine contract keeps its own exclusive or shared mark: two providers of an exclusive one stop the start and the message names both.
- Disabling the plugin disables all its engine contracts and its hard dependents.
- A plugin with `extension` in its kind is WebAssembly. The SDK builds WebAssembly only, because the host loads components; a native foundation is Rust inside the host (`NativeFoundation`) and has the kind `foundation` alone.

## One ID or several

- One ID, both kinds: the engine and the logic share state and are on together.
- Several IDs under one parent in one crate (an engine ID and a logic ID, each its own `[[plugin]]`): an admin can turn the logic off and keep the engine. Share state through a component both name in `components`.

## Caller and calls

```rust,ignore
// skills/orewyn-foundation/examples/physics/caller/src/lib.rs
orewyn::contract!("test:engine-motion/api@1.0" as motion);
```

A handler on `orewyn:status/ping` has no world, so a plugin that has one cannot run at world or region scope. See `orewyn-scopes`.

## A storage provider as example

`polar:storage` is a first-party, native provider of `orewyn:world-storage/api`: `open` reads one file into memory, `load` answers from it, `save` writes the whole file and `close` drops it. A world picks it with `storage = "polar:storage"` and gives the file in `path`, which is what `open` gets as settings. A storage plugin of your own implements the same four functions. `orewyn convert` cannot read a storage that is a plugin, because the contract has no call that lists chunks.

## Does not cover

Contracts that a plugin defines: `orewyn-contracts`. Scopes: `orewyn-scopes`. Logic: `orewyn-extension`. Design: [plugins design](../../docs/design/plugins.md), [contracts guide](../../docs/guides/sdk/contracts.md).
