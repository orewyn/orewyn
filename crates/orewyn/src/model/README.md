<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::model

Purpose: neutral types that the edge and the kernel share, so the edge never hands a Java type to the rest of the instance. Text components, the status request and decision, the player profile, the connection facts, and the bounded channels between the edge and the kernel.

Public API: `Text`, `StatusView`, `StatusRequest`, `StatusDecision`, `PlayerProfile`, `ConnectionInfo`, `check_png_64x64`, `edge_channel`, `EdgeLink`, `EdgeEvents`.

Must not depend on: `orewyn::protocol`, Wasmtime.

Since 0.0.3: `WorldInfo`, `WorldSet` and `PlayerCommand` (respawn and system message), and the per-player command channel that `EdgeLink::joined` returns.

Since 0.0.4: `LoginRequest`, `LoginDecision`, `EdgeLink::login` and `PlayerCommand::TabList`.

Since 0.0.5: `StableHasher` and `hash_bytes`, FNV-1a with a fixed encoding, for digests that must be equal between runs ([ADR 0061](../../../../docs/adr/0061-the-stable-hash.md)).

Also since 0.0.5: the types that the kernel drains from the edge derive `serde`, and `Input` (a join, a leave, a login or a status request) with `EdgeLink::feed` lets a replay feed recorded inputs to the kernel ([ADR 0059](../../../../docs/adr/0059-the-replay-boundary-at-the-kernels-input.md)).

Since 0.0.6: `PlayerMoved` (a position and rotation from the edge; non-finite values are refused), `EdgeLink::moved` and the bounded moves channel, `Input::Moved` for replays, and `Section`, `RegionKey` ([ADR 0199](../../../../docs/adr/0199-movement-validation-behind-the-movement-event.md), [ADR 0064](../../../../docs/adr/0064-sections-and-footprints.md)).

`PlayerCommand::Vanished` tells a player's edge to leave them out of the server list ping and Query. `PlayerCommand::Outline` gives an entity on the client a glowing outline with its colour, or ends it.

`world_storage`: the `WorldStorage` trait and `WorldMeta`, between the kernel and the built-in storages ([ADR i1174](../../../../docs/adr/i1174-world-storage-lives-in-the-instance.md)).

`lighting` and `world_upgrade`: the `Lighting` and `WorldUpgrader` traits and the upgrade kinds, between the instance and its built-in providers ([ADR i1178](../../../../docs/adr/i1178-lighting-and-upgrade-traits-live-in-the-instance.md)).

Since 0.2.2: `item` (the item stack, item table, recipes, the screen and click types, and the `ContainerFormat` trait).

Since 0.2.0: `SavedPlayer` and `PlayerStore` (player data), `Tracked` and `Stance` (what a client learns about other players) and `PlayerCommand::Payload`. `statistics` holds the counter store of a player and its `stats/<uuid>.json` form; `SavedPlayer` carries it.
