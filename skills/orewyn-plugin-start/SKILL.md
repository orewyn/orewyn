---
name: orewyn-plugin-start
description: Use when starting an orewyn plugin or deciding what it does: game logic, engine contracts or both, one plugin ID or several, which template, and the first keys of orewyn.toml.
---
Preview: this API can still change.

# Start an orewyn plugin

Use this skill first. It picks the template, then hands over to the skill that fits.

## 1. What the plugin does

There is one kind of plugin. It may provide engine contracts, hear events, add commands and claim blocks, in any mix.

| The plugin... | Next skill |
|---|---|
| adds game logic (events, data) | `orewyn-game-logic` |
| provides an engine contract (the core defines and calls it) | `orewyn-provider` |
| defines or calls a contract of its own | `orewyn-contracts` |

A plugin cannot define an engine contract. The SDK builds WebAssembly only.

## 2. One ID or several

- One ID: the engine part and the game logic share state and are always on together.
- Several IDs under one parent (a parent such as `acme:physics` and its children) in one crate: an admin can turn the game logic off and keep the engine. Disable a parent to disable its children; a child setting wins. Each `[[plugin]]` then names its ID in `#[orewyn::plugin(id = "...")]`.

IDs are `namespace:name`, lowercase; a name nests with `/`.

## 3. Pick the template

| Template | Use it for |
|---|---|
| `plugin` (default) | one handler and one component |
| `contract` | a plugin that provides a contract and one that calls it |
| `provider` | one plugin that provides engine contracts and handles an event, with a caller for its tests |
| `mob` | a mob of your own that walks, chooses and despawns (see orewyn-mob) |

```sh
cargo orewyn new my-plugin --template plugin
cd my-plugin
cargo orewyn build
cargo orewyn test
```

`cargo orewyn new` takes the templates and these skills from the checkout that `cargo-orewyn` was installed from, so keep that checkout. It installs the skills into the crate (`--no-skills` leaves them out). `cargo orewyn skills` updates them ([skills guide](../../docs/guides/sdk/skills.md)).

## 4. The first keys of `orewyn.toml`

```toml manifest
[[plugin]]
id = "acme:online-motd"
version = "0.1.0"
roles = ["game"]

[plugin.permissions]
request = ["host:players/read"]

[plugin.events."orewyn:status/ping"]
sets = ["motd"]

[plugin.queries.players]
read = ["host:player/profile"]
```

`roles` says where the plugin loads in a [cluster](../../docs/guides/clusters.md#plugins): `game` (the default, also a standalone instance), `proxy`, `service` (the provider of a contract that the whole cluster shares, see `orewyn-contracts`), or more than one. A proxy raises only `orewyn:player/login`, so a plugin with `roles = ["proxy"]` cannot subscribe to another host event.

An instance keeps a plugin off until its `orewyn.toml` approves the permissions; the instance prints the lines to add ([plugin guide](../../docs/guides/plugins.md)). `cargo orewyn test` approves them itself.

The manifest is the source of truth: the macros check the code against it. The other keys are `requires`, `optional`, `provides`, `components`, `dropped-components`, `band`, `limits` (a longer call or more memory, see [limits](../../docs/guides/sdk/limits.md); only for measured need, the admin must allow it), `cookies` (the client cookies read at login, see orewyn-game-logic) and `files` (default files for the plugin's folder, see orewyn-game-logic); the skills below say when to use each. Asking for a host contract permission (`host:worlds/read`, `host:worlds/manage`, `host:players/message`, `host:players/state`, `host:players/change`, `host:progress/read`, `host:progress/write`, `host:schedule/timers`, `host:commands/run`, `host:clients/read`, `host:clients/manage`, `host:settings/read`, `host:settings/write`, `host:display/write`, `host:menus/write`, `host:dialogs/write`, `host:inventory/read`, `host:inventory/write`, `host:maps/write`, `host:blocks/read`, `host:blocks/write`, `host:loot/write`, `host:recipes/write`, `host:recipes/read`, `host:advancements/write`, `host:advancements/read`, `host:saved-worlds/manage`, `host:saved-worlds/delete`, `host:templates/write`, `host:storage/write`, `host:database/use`, `host:structures/read`, `host:images/render`, `host:jobs/run`, `host:profiles/read`, `host:paths/find`, `host:sensors/read`, `host:vibrations/read`, `host:rays/read`, `host:http/serve`, `host:http/send`, `host:instance/read`, `host:instance/manage`, `host:views/read`, `host:registry/read`, `host:vanilla-data/read`, `host:old-chunks/read`, `host:data/read`, `host:data/write`, `host:placeholders/read`, `host:placeholders/write`) builds the crate against the world plugin world, and `cargo orewyn build` refuses a host import whose permission the manifest does not ask for.

## 5. The smallest plugin

```rust,ignore
// skills/orewyn-plugin-start/examples/online-motd/src/lib.rs
#[orewyn::plugin]
struct OnlineMotd;

#[orewyn::handlers]
impl OnlineMotd {
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        let online = ctx.query("players").map_or(0, |q| q.rows());
        Decisions::new().set_motd(text!("{} players online", online))
    }
}
```

The worked example is `examples/online-motd`. Finish with a passing `cargo orewyn test` run.

## Does not cover

Handlers and data: `orewyn-game-logic`. A vanilla block that behaves as the plugin says (`[plugin.blocks]`): `orewyn-game-logic` and [blocks](../../docs/guides/sdk/blocks.md). Engine contracts: `orewyn-provider`. Contracts between plugins: `orewyn-contracts`. State for each world: [worlds](../../docs/guides/sdk/scopes.md). Reload: `orewyn-reload`. Tests: `orewyn-testing`. Docs: [getting started](../../docs/guides/sdk/getting-started.md), [concepts](../../docs/guides/sdk/concepts.md), [limits](../../docs/guides/sdk/limits.md), [plugins design](../../docs/design/plugins.md).
