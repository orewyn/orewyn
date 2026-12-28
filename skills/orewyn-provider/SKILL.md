---
name: orewyn-provider
description: Use when an orewyn plugin provides one or several engine contracts, alone or together with game logic, and when choosing one plugin ID or several for an engine and its logic.
---
Preview: this API can still change.

# Provide an engine contract

An engine contract is a contract that the core defines (marked `orewyn:contract engine` in the WIT of orewyn) and calls, and that a plugin provides. A plugin cannot define one. the agent skills milestone has two test engine contracts: `test:engine-motion/api` (exclusive, one provider) and `test:engine-collision/api` (shared, many providers). The only real one for plugins is `orewyn:world-gen/api` (exclusive, routed by world). It carries chunks as bytes in the formats of the `orewyn_shared::world` crate; `test:flat` (`test/plugins/flat`) implements it as WebAssembly; the `orewyn-generator` skill teaches it. A plugin that implements an engine contract builds with `cargo orewyn build`, which makes the bindings of the contract. A world picks its generator with `generator` in its config. `orewyn:mobs/api` (exclusive) runs the mobs of a world that names it in `mobs`; use `orewyn::mob_provider`. Each `MobType` of `types` carries `rules` (`MobRules`: breeding, taming, shearing, grazing, laying); in such a world a type without a rule does not do it, and vanilla's rules do not apply. `Taming` names `items`, any of which does; with `trusts` the mob gets no owner and no order to sit, as an ocelot, and `senses.tamed` is true. A wild mob is not fed by an item that tames it. A mind has a baby by setting `mate` of `MobAction` to a mob in love (`peers`, or `near` for another type); a mate of another type needs `baby`, the type of the baby. A `MobType` with a `mount` (`Mount`: `seats`, `saddle`, `steer`, `speed`, `jump`, `flight`, `breaks_in`, `wears`, `chest`) can be ridden; `senses.riders` names the riders and `throws` of `MobAction` throws them off; the vanilla client steers only the types that it steers in vanilla. A `breaks_in` mount is got on bare and `tames` of `MobAction` gives it to its rider (`senses.tamed`); `MobRules::wild_young` has the young of tamed ones born wild. A player or a dispenser puts its `saddle`, one item of `wears` (horse armour, a carpet) and, with `chest` above 0 (columns of 3 slots, up to 5), a chest on a grown mount that is not wild; its screen shows them for the horse family and nautiluses, and it drops them when it dies. `attributes` of `MobAction` (`MobAttributes`: `speed`, `jump`, `health`, `strength` for the columns of its own chest, 0 for the type's) gives one mob its own values, which `senses.attributes` and, for a baby, `senses.parents` tell back. `MobRules::gear` arms new mobs, `wants` of a `MobType` has minds told of loose items (`MobSenses::items`, then `MobAction::take`, `throw_item` and `consumes`, which uses up one held item; `keep` makes what it holds, such as an item that `equip_any` put there, drop for certain), and a click with an item of `clicks` (`EMPTY_HAND` is an empty hand, `ANY_CLICK` every click) goes to the mind (`MobSenses::clicked`, answered by `MobAction::answer` in that tick, where `Give` and `Take` pass an item into and out of the mob's main hand). `wants` of `MobAction` replaces the type's list for one mob; `MobSenses::note` and `jukebox` say what plays near it; `duplicate` makes another mob of the type, which needs a `breeding` rule whose `rest` both take (`senses.resting`). Its `spawns` function lists which mobs spawn by themselves in each biome and structure, instead of the vanilla lists, so an empty answer means none do. A mind changes how its mob looks with `looks` of its `MobAction` (`MobLooks::default().name("variant", "ashen").flag("sitting", true)`; also `pose`, `collar_color` and a fox's `crouching`, `interested`, `pouncing` and `faceplanted` flags), set only when it changes (a `copper_golem` has `weather_state` and `state`; an `armadillo` and a `sniffer` have `state`); a key the type lacks, or `baby` and `size`, is refused and logged. `becomes` of `MobAction` turns the mob into another type in place (a drowning zombie), which keeps its name, gear, age, vehicle, riders and whether it despawns; a mob that rides is asked too, and of its answer only `looks` and `becomes` count ([guide](../../docs/guides/sdk/mob-providers.md), `test/plugins/herd`).

## Steps

1. Start from the template: `cargo orewyn new physics --template provider`.
2. List every engine contract the plugin provides under `provides`. It may provide several, and other contracts beside them.
3. Implement each with `#[orewyn::provides]`: one impl block for each contract.
4. Test it with a caller plugin, because a plugin cannot call its own contracts.

```toml manifest
[[plugin]]
id = "acme:physics"
version = "0.1.0"

[plugin.provides]
"test:engine-motion/api" = "1.0"
"test:engine-collision/api" = "1.0"

[plugin.events."orewyn:status/ping"]
sets = ["motd"]
```

```rust,ignore
// skills/orewyn-provider/examples/physics/engine/src/lib.rs
#[orewyn::provides("test:engine-motion/api@1.0")]
impl Engine {
    fn speed_of(&mut self, _who: Who) -> Result<u32, String> {
        Ok(BASE_SPEED)
    }
```

The signature is the WIT's: every function returns `result<_, string>`. A handle is the WIT type (`orewyn::world::host::types::handles::PlayerHandle`); a caller passes `player.to_wit()`.

## Rules the host enforces

- A plugin that provides an engine contract may also hear events, add commands and claim blocks.
- A provider serves every world. Each engine contract keeps its own exclusive or shared mark: two providers of an exclusive one stop the start and the message names both.
- Disabling the plugin disables all its engine contracts and its hard dependents.
- While a world uses it, the instance never pauses it: a failed call is tried again with a new copy, and a toggle applies at the next start ([plugins guide](../../docs/guides/plugins.md#plugins-that-a-world-uses)).
- The SDK builds WebAssembly only, because the host loads components. A native plugin is Rust inside the host (`NativePlugin`): it updates only with a restart.

## One ID or several

- One ID: the engine and the logic share state and are on together.
- Several IDs under one parent in one crate (an engine ID and a logic ID, each its own `[[plugin]]`): an admin can turn the logic off and keep the engine. Share state through a component: the engine ID names it in `components`, and the logic ID names it in its queries. A second definition stops a start or refuses a reload. To write it, the logic ID asks for the permission `host:components/write:<component>`.

## Caller and calls

```rust,ignore
// skills/orewyn-provider/examples/physics/caller/src/lib.rs
orewyn::contract!("test:engine-motion/api@1.0" as motion);
```

## Not for storage, lighting or upgrades

Do not write a plugin for storage, lighting or upgrades: there is no contract for any of them, the storage of a service instance included. A world uses only the built-in storages and `vanilla:lighting` ([ADR-0476](../../docs/adr/ADR-0476-storage-is-not-a-plugin-contract.md), [ADR-0479](../../docs/adr/ADR-0479-only-generation-is-a-plugin-engine-contract.md)). To write a world to a file from a plugin, use the exports of `host:storage/write`.

## Does not cover

Contracts that a plugin defines: `orewyn-contracts`. Logic: `orewyn-game-logic`. Design: [plugins design](../../docs/design/plugins.md), [contracts guide](../../docs/guides/sdk/contracts.md).
