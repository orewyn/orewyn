---
name: loam-plugin-start
description: Use when starting a Loam plugin or deciding what kind it is: foundation, extension or both, one plugin ID or several, which template, and the first keys of loam.toml.
---
Preview: this API changes before 0.7.3.

# Start a Loam plugin

Use this skill first. It picks the kind and the template, then hands over to the skill that fits.

## 1. Pick the kind

| The plugin... | Kind | Next skill |
|---|---|---|
| adds game logic (events, data) | `extension` | `loam-extension` |
| implements an engine contract (the core defines it) | `foundation` | `loam-foundation` |
| does both, sharing state | `["foundation", "extension"]` | `loam-foundation` |
| defines or calls a contract of its own | any | `loam-contracts` |

A plugin with the kind `foundation` provides at least one engine contract, and only a foundation provides one. A plugin cannot define an engine contract. Only `foundation` alone can be native; the SDK builds WebAssembly only.

## 2. One ID or several

- One ID with both kinds: the engine part and the game logic share state and are always on together.
- Several IDs under one parent (a parent such as `acme:physics` and its children) in one crate: an admin can turn the game logic off and keep the engine. Disable a parent to disable its children; a child setting wins. Each `[[plugin]]` then names its ID in `#[loam::plugin(id = "...")]`.

IDs are `namespace:name`, lowercase; a name nests with `/`.

## 3. Pick the template

| Template | Use it for |
|---|---|
| `extension` | one handler and one component |
| `scoped` | a plugin that is safe at world and region scope |
| `contract` | a plugin that provides a contract and one that calls it |
| `foundation` | one plugin that is a foundation and an extension, with a caller for its tests |

```sh
cargo loam new my-plugin --template extension
cd my-plugin
cargo loam build
cargo loam test
```

`cargo loam new` also installs these skills into the crate (`--no-skills` leaves them out). `cargo loam skills` updates them ([skills guide](../../docs/guides/sdk/skills.md)).

## 4. The first keys of `loam.toml`

```toml manifest
[[plugin]]
id = "acme:online-motd"
version = "0.1.0"
kind = "extension"
roles = ["game"]

[plugin.permissions]
request = ["host:players/read"]

[plugin.events."loam:status/ping"]
sets = ["motd"]

[plugin.queries.players]
read = ["host:player/profile"]
```

The manifest is the source of truth: the macros check the code against it. The other keys are `requires`, `optional`, `provides`, `scaling`, `components`, `dropped-components`, `band` and `files` (default files for the plugin's folder, see loam-extension); the skills below say when to use each. Asking for a host contract permission (`host:worlds/read`, `host:worlds/manage`, `host:players/message`, `host:bus/send`, `host:clients/read`, `host:clients/manage`, `host:settings/read`, `host:display/write`, `host:menus/write`, `host:blocks/read`, `host:blocks/write`, `host:templates/write`, `host:database/use`, `host:structures/read`) builds the crate against the world plugin world, and `cargo loam build` refuses a host import whose permission the manifest does not ask for.

## 5. The smallest plugin

```rust,ignore
// skills/loam-plugin-start/examples/online-motd/src/lib.rs
#[loam::plugin]
struct OnlineMotd;

#[loam::handlers]
impl OnlineMotd {
    #[loam::on("loam:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        let online = ctx.query("players").map_or(0, |q| q.rows());
        Decisions::new().set_motd(text!("{} players online", online))
    }
}
```

The worked example is `examples/online-motd`. Finish with a passing `cargo loam test` run.

## Does not cover

Handlers and data: `loam-extension`. Engine contracts: `loam-foundation`. Contracts between plugins: `loam-contracts`. Scopes: `loam-scopes`. Reload: `loam-reload`. Tests: `loam-testing`. Docs: [getting started](../../docs/guides/sdk/getting-started.md), [concepts](../../docs/guides/sdk/concepts.md), [limits](../../docs/guides/sdk/limits.md), [plugins design](../../docs/design/plugins.md).
