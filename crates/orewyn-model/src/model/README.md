<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::model

Purpose: neutral types that the edge and the kernel share, so the edge never hands a Java type to the rest of the instance. Text components, the status request and decision, the player profile, the connection facts, and the bounded channels between the edge and the kernel.

Public API: `Text`, `StatusView`, `StatusRequest`, `StatusDecision`, `PlayerProfile`, `ConnectionInfo`, `check_png_64x64`, `edge_channel`, `EdgeLink`, `EdgeEvents`.

Must not depend on: `orewyn::protocol`, Wasmtime.

`WorldInfo`, `WorldSet` and `PlayerCommand` (respawn and system message), and the per-player command channel that `EdgeLink::joined` returns.

`LoginRequest`, `LoginDecision`, `EdgeLink::login` and `PlayerCommand::TabList`.

`StableHasher` and `hash_bytes`, FNV-1a with a fixed encoding, for digests that must be equal between runs ([ADR-0054](../../../../docs/adr/ADR-0054-the-stable-hash.md)).

The types that the kernel drains from the edge derive `serde`, and `Input` (a join, a leave, a login or a status request) with `EdgeLink::feed` lets a replay feed recorded inputs to the kernel ([ADR-0052](../../../../docs/adr/ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

`PlayerMoved` (a position and rotation from the edge; non-finite values are refused), `EdgeLink::moved` and the bounded moves channel, `Input::Moved` for replays, and `Section`, `RegionKey` ([ADR-0150](../../../../docs/adr/ADR-0150-movement-validation-behind-the-movement-event.md), [ADR-0056](../../../../docs/adr/ADR-0056-sections-and-footprints.md)).

`PlayerCommand::Vanished` tells a player's edge to leave them out of the server list ping and Query. `PlayerCommand::Nickname` names the player in both by their nickname. `PlayerCommand::Outline` gives an entity on the client a glowing outline with its colour, or ends it. `PlayerCommand::Disguise` says as what the client shows a player from the next time that the player comes into view.

`world_storage`: the `WorldStorage` trait and `WorldMeta`, between the kernel and the built-in storages ([ADR-0478](../../../../docs/adr/ADR-0478-world-storage-lives-in-the-instance.md)).

`lighting` and `world_upgrade`: the `Lighting` and `WorldUpgrader` traits and the upgrade kinds, between the instance and its built-in providers ([ADR-0480](../../../../docs/adr/ADR-0480-lighting-and-upgrade-traits-live-in-the-instance.md)).

`item` (the item stack, item table, recipes, the screen and click types, and the `ContainerFormat` trait).

`SavedPlayer` and `PlayerStore` (player data), `Tracked` and `Stance` (what a client learns about other players) and `PlayerCommand::Payload`. `statistics` holds the counter store of a player and its `stats/<uuid>.json` form; `SavedPlayer` carries it.
