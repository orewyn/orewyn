---
name: orewyn-scopes
description: Use when making an orewyn plugin safe at world or region scope: the scaling key, state keyed by world or region, the message bus, merge and split hooks, and reading a scope test failure.
---
Preview: this API changes before 0.7.3.

# Scopes

A plugin runs at instance, world or region scope. `scaling.safe` is a promise that it gives the same results at every scope it lists. `cargo orewyn test` checks the promise with `.at_every_declared_scope()`.

## Steps

1. Declare the scopes in the manifest.
2. Keep every piece of state in a component, or move it with the hooks. Memory state about more than one entity breaks the promise.
3. Use the message bus for anything that crosses copies.
4. Test at every declared scope.

```toml manifest
[[plugin]]
id = "acme:welcome"
version = "0.1.0"
kind = "extension"

[plugin.scaling]
safe = ["world", "region"]

[plugin.permissions]
request = ["host:players/read", "host:players/message"]

[plugin.components."acme:welcome/ticks"]
size = 4

[plugin.queries.players]
read = ["host:player/profile", "acme:welcome/ticks"]
write = ["acme:welcome/ticks"]
```

```rust,ignore
// skills/orewyn-scopes/examples/welcome/src/lib.rs
#[orewyn::tick]
fn count(&mut self, ctx: &mut Ctx) {
```

## What breaks the promise

Memory state about many entities, looking at the whole instance (a count of visible players differs per scope), and timing from the start of a copy. Handlers on events with no world (`orewyn:status/ping`) cannot run at world or region scope: the host refuses the scope.

## Hooks and messages

`#[orewyn::merge_out]` and `#[orewyn::merge_in]` move state when regions merge; `#[orewyn::split_out]` and `#[orewyn::split_in]` when one splits (`orewyn::hooks`). `ctx.send_to_world(name, bytes)` and `ctx.send_to_region(key, bytes)` send to another copy; the receiver handles it with `#[orewyn::message]` at the next tick.

A timer (`ctx.after`, `ctx.every`) needs no hooks. At region scope the region copies of a world share the timers and each is told when one is due: act only when what the name is about is in the copy (find the player in a query, else return). `ctx.cancel` cancels for the world. See [timers](../../docs/guides/sdk/scopes.md#timers).

## Many copies of one template

A minigame plugin at world scope runs once in each copy of a template (select them with `worlds = ["acme:match-*"]`). Each plugin copy sees only its own world: its events, rows and blocks. Keep match state keyed by nothing but the world, so it dies with the world. `ctx.set_blocks` in one copy of the template never changes another. After `orewyn:world/reset`, reset the match state too: the reset restores blocks, not plugin memory.

## Reading a failure

```text
the declaration is wrong: acme:wrong-scope declares `region` in [scaling] safe, but the scenario gives different results at region scope than at instance scope.
```

The message names the first difference and two replay files. Fix the plugin (usually: move the state into a component) or remove the scope from `safe`. Replay with `cargo orewyn test --replay <file>`. Never remove the test to make it pass.

## Does not cover

Reload and traps: `orewyn-reload`. Test details: `orewyn-testing`. Docs: [scopes guide](../../docs/guides/sdk/scopes.md).
