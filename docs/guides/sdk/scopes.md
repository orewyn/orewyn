# Scopes

Preview: this API changes before 0.7.3.

A plugin runs at one of three scopes: **instance** (one copy for the whole instance), **world** (one copy per world) and **region** (one copy per region of a world). The admin sets it with `scope = "..."` in the plugin's config table. The plugin's manifest lists the scopes it supports in `[scaling] safe`; the host refuses any other ([plugins guide](../plugins.md)).

`safe` is a promise: the plugin gives the same results at every scope it lists. This guide is about keeping the promise, and about how `cargo orewyn test` checks it.

## What breaks the promise

- **State in the plugin's memory that is about more than one entity.** A counter of all players is a different number in each copy. Keep such state in a component, or merge it with the hooks below.
- **Looking at the whole instance.** A plugin that counts the players it can see sees all of them at instance scope and the players of one region at region scope.
- **Timing based on when the copy started.** A copy at region scope starts later than the copy at instance scope.

The `wrong-scope` example in `templates/tests/wrong-scope` does the second one: it tells each player how many players it can see. `cargo orewyn test` fails it with:

```text
the declaration is wrong: acme:wrong-scope declares `region` in [scaling] safe, but the scenario gives different results at region scope than at instance scope.
```

## Keep state with hooks

A region copy is dropped when its region merges with another, and a new one starts when a region splits. State in the plugin's memory is lost unless the plugin moves it:

| Attribute | Called | Does |
|---|---|---|
| `#[orewyn::merge_out]` | A region ends in a merge | Returns bytes for the region that takes over |
| `#[orewyn::merge_in]` | The surviving region gets those bytes | Adds them to its state |
| `#[orewyn::split_out]` / `#[orewyn::split_in]` | A region splits | Gives each new region its share |

A plugin that has memory state and no hooks fails at region scope in the harness. The `scoped` template avoids the problem: its only state is a component, which the host keeps.

## Timers

A [timer](events.md#timers) needs no hooks. At world scope it belongs to the world's copy. At region scope the region copies of a world share the timers, because players and entities move between regions: each copy is told when one is due, so act only when the player or entity of the name is in the copy (a query has it), and do nothing otherwise. Cancelling a name in one region cancels it for the world. Merges and splits change nothing. A timer about no one, such as a countdown, runs in every region copy, so tell the players of your query and they hear it once. A one-shot due while the world has no region copy, as with no players, waits for one; a repeat skips those ticks. Each new region copy runs `#[orewyn::start]`, so an `after` there starts its delay again for the whole world: schedule it on an event instead, or use `every`. Region copies do not see each other's calls of the same tick.

## Messages between copies

`ctx.send_to_world(name, bytes)` and `ctx.send_to_region(key, bytes)` send bytes to another copy; the receiver gets them with a `#[orewyn::message]` method at the start of the next tick, in the order of the sender's world, region and sequence number. Needs `host:bus/send` and the `world-plugin` or `scoped-plugin` cargo feature of `orewyn`.

## Test it

```rust,ignore
// templates/scoped/tests/scenario.rs
Scenario::new()
    .plugin_under_test()
    .player("alice")
    .player("bob")
    .steps(20)
    .at_every_declared_scope()
```

See [testing](testing.md).
