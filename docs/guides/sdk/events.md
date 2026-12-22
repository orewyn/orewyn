# Events

Preview: this API changes before 0.7.3.

An event is something the server raises: a server list request, a login, a join, a player entering or leaving a world, or an event that another plugin defines. A plugin subscribes in two places: the manifest and a handler method.

```toml
# loam.toml
[plugin.events."loam:status/ping"]
sets = ["motd"]
```

```rust,ignore
// templates/extension/src/lib.rs
#[loam::on("loam:status/ping")]
fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
```

The macro checks, at compile time, that the event is in the manifest, that the method's event type matches the ID, and that the decisions you make are ones the event allows.

## Decisions

A decision is a change to the event's outcome: set a field (`set_motd`), transform one with steps, cancel the event. Each event has its own builder, `Decisions<E>`, so a ping has no `cancel`. The fields are the ones in the [events reference](../../reference/events.md); the builders are generated from the same table, and a test compares them with the sidecar so they cannot drift.

```rust
use loam::prelude::*;

fn motd(pings: u32) -> Decisions<StatusPing> {
    Decisions::new().set_motd(text!("Ping {}", pings).color("gold"))
}
# let _ = motd(1);
```

## Reactions and world events

`#[loam::react]` handles an event after the decisions are made, without deciding. `#[loam::on_world]` handles `loam:world/player-entered` and `player-left`. `#[loam::tick]` runs a system each tick; `#[loam::message]` handles a message from another copy of the plugin ([scopes](scopes.md)).

## Client events

What a client does in play raises an event: `PlayerMove` for each movement packet and `PlayerPong` for the answer to `ctx.ping(player, number)`. Both carry `seq`, which orders a client's events across the two types, because each type arrives in its own batch. Cancel a move to set the client back to its last accepted position:

```rust
use loam::prelude::*;

fn check(ev: &PlayerMove) -> Decisions<PlayerMove> {
    match ev.position {
        Some([_, y, _]) if y > 320.0 => Decisions::new().cancel(),
        _ => Decisions::new(),
    }
}
# let _ = check;
```

The manifest asks for it with `sets = ["cancel"]` under `[plugin.events."loam:player/move"]`. A plugin that subscribes to no client event costs nothing for them.

## Plugin-defined events

A plugin defines an event in its manifest and raises it with `ctx.raise("acme:shop/opened", bytes)`. Other plugins subscribe with the same `on` attribute. See the [events guide for admins](../events.md) for how the host orders decisions.
