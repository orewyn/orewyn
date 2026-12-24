---
name: orewyn-plugin-start
description: Use when starting an orewyn plugin or deciding what kind it is: foundation, extension or both, one plugin ID or several, which template, and the first keys of orewyn.toml.
---
Preview: this API changes before 0.7.3.

# Start an orewyn plugin

Use this skill first. It picks the kind and the template, then hands over to the skill that fits.

## 1. Pick the kind

| The plugin... | Kind | Next skill |
|---|---|---|
| adds game logic (events, data) | `extension` | `orewyn-extension` |
| implements an engine contract (the core defines it) | `foundation` | `orewyn-foundation` |
| does both, sharing state | `["foundation", "extension"]` | `orewyn-foundation` |
| defines or calls a contract of its own | any | `orewyn-contracts` |

A plugin with the kind `foundation` provides at least one engine contract, and only a foundation provides one. A plugin cannot define an engine contract. Only `foundation` alone can be native; the SDK builds WebAssembly only.

## 2. One ID or several

- One ID with both kinds: the engine part and the game logic share state and are always on together.
- Several IDs under one parent (a parent such as `acme:physics` and its children) in one crate: an admin can turn the game logic off and keep the engine. Disable a parent to disable its children; a child setting wins. Each `[[plugin]]` then names its ID in `#[orewyn::plugin(id = "...")]`.

IDs are `namespace:name`, lowercase; a name nests with `/`.

## 3. Pick the template

| Template | Use it for |
|---|---|
| `extension` | one handler and one component |
| `scoped` | a plugin that is safe at world and region scope |
| `contract` | a plugin that provides a contract and one that calls it |
| `foundation` | one plugin that is a foundation and an extension, with a caller for its tests |
| `mob` | a mob of your own that walks, chooses and despawns (see orewyn-mob) |

```sh
cargo orewyn new my-plugin --template extension
cd my-plugin
cargo orewyn build
cargo orewyn test
```

`cargo orewyn new` also installs these skills into the crate (`--no-skills` leaves them out). `cargo orewyn skills` updates them ([skills guide](../../docs/guides/sdk/skills.md)).

## 4. The first keys of `orewyn.toml`

```toml manifest
[[plugin]]
id = "acme:online-motd"
version = "0.1.0"
kind = "extension"
roles = ["game"]

[plugin.permissions]
request = ["host:players/read"]

[plugin.events."orewyn:status/ping"]
sets = ["motd"]

[plugin.queries.players]
read = ["host:player/profile"]
```

`roles` says where the plugin loads in a [cluster](../../docs/guides/clusters.md#plugins): `game` (the default, also a standalone instance), `proxy`, or both. A proxy raises only `orewyn:player/login`, so a plugin with `roles = ["proxy"]` cannot subscribe to another host event.

<<<<<<< HEAD
The manifest is the source of truth: the macros check the code against it. The other keys are `requires`, `optional`, `provides`, `scaling`, `components`, `dropped-components`, `band`, `limits` (a longer call or more memory, see [limits](../../docs/guides/sdk/limits.md); only for measured need, the admin must allow it), `cookies` (the client cookies read at login, see orewyn-extension) and `files` (default files for the plugin's folder, see orewyn-extension); the skills below say when to use each. Asking for a host contract permission (`host:worlds/read`, `host:worlds/manage`, `host:players/message`, `host:players/state`, `host:players/change`, `host:bus/send`, `host:schedule/timers`, `host:clients/read`, `host:clients/manage`, `host:settings/read`, `host:display/write`, `host:menus/write`, `host:dialogs/write`, `host:inventory/read`, `host:inventory/write`, `host:blocks/read`, `host:blocks/write`, `host:loot/write`, `host:recipes/write`, `host:saved-worlds/manage`, `host:saved-worlds/delete`, `host:templates/write`, `host:storage/write`, `host:database/use`, `host:structures/read`, `host:images/render`, `host:profiles/read`, `host:paths/find`, `host:sensors/read`, `host:rays/read`, `host:http/serve`, `host:instance/read`, `host:registry/read`, `host:data/read`, `host:data/write`) builds the crate against the world plugin world, and `cargo orewyn build` refuses a host import whose permission the manifest does not ask for.
=======
The manifest is the source of truth: the macros check the code against it. The other keys are `requires`, `optional`, `provides`, `scaling`, `components`, `dropped-components`, `band`, `limits` (a longer call or more memory, see [limits](../../docs/guides/sdk/limits.md); only for measured need, the admin must allow it), `cookies` (the client cookies read at login, see orewyn-extension) and `files` (default files for the plugin's folder, see orewyn-extension); the skills below say when to use each. Asking for a host contract permission (`host:worlds/read`, `host:worlds/manage`, `host:players/message`, `host:players/state`, `host:players/change`, `host:bus/send`, `host:schedule/timers`, `host:clients/read`, `host:clients/manage`, `host:settings/read`, `host:display/write`, `host:menus/write`, `host:dialogs/write`, `host:dialogs/commands`, `host:inventory/read`, `host:inventory/write`, `host:blocks/read`, `host:blocks/write`, `host:loot/write`, `host:recipes/write`, `host:templates/write`, `host:storage/write`, `host:database/use`, `host:structures/read`, `host:images/render`, `host:profiles/read`, `host:paths/find`, `host:sensors/read`, `host:rays/read`, `host:http/serve`, `host:instance/read`, `host:registry/read`, `host:data/read`, `host:data/write`, `host:placeholders/read`, `host:placeholders/write`) builds the crate against the world plugin world, and `cargo orewyn build` refuses a host import whose permission the manifest does not ask for.
>>>>>>> origin/main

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

Handlers and data: `orewyn-extension`. Engine contracts: `orewyn-foundation`. Contracts between plugins: `orewyn-contracts`. Scopes: `orewyn-scopes`. Reload: `orewyn-reload`. Tests: `orewyn-testing`. Docs: [getting started](../../docs/guides/sdk/getting-started.md), [concepts](../../docs/guides/sdk/concepts.md), [limits](../../docs/guides/sdk/limits.md), [plugins design](../../docs/design/plugins.md).
