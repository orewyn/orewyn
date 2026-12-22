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

What a client does in play raises an event. `PlayerMove` for each movement packet and `PlayerPong` for the answer to `ctx.ping(player, number)`. Both carry `seq`, which orders a client's events across the two types, because each type arrives in its own batch. Cancel a move to set the client back to its last accepted position:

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

### Hands, slot and payloads

A `world-plugin` or `scoped-plugin` crate subscribes to what a player's client does. Each event has `player` and `seq`, which orders the events of a client across types; events of one type arrive in one batch, so compare `seq` when the order between types matters.

| Event | SDK type | Fields | Cancel |
|---|---|---|---|
| `loam:player/swing` | `PlayerSwing` | none: a swing at nothing | no |
| `loam:player/dig` | `PlayerDig` | `stage` (`DigStage`), `block`, `face` (`BlockFace`) | yes |
| `loam:player/use-on-block` | `PlayerUseOnBlock` | `hand`, `block`, `face`, `cursor`, `inside` | yes |
| `loam:player/use-item` | `PlayerUseItem` | `hand`, `rotation` | no |
| `loam:player/held-slot` | `PlayerHeldSlot` | `slot`, 0 to 8 | no |
| `loam:player/payload` | `PlayerPayload` | `channel`, `data` | no |

```toml
# loam.toml
[plugin.events."loam:player/dig"]
sets = ["cancel"]
react = true
```

A cancelled event reaches no `#[loam::react]` handler. No client can break or place a block yet, so a cancel changes nothing that the player sees. The values are what the client claims: check the reach and the face yourself.

## Chat

`loam:player/chat` is raised for each chat message before anyone sees it. Subscribe with the kinds you use, in `loam.toml`:

```toml
[plugin.events."loam:player/chat"]
decide = { cancel = ["cancel"], message = ["set"], format = ["set"], recipients = ["remove"] }
```

```rust
use loam::prelude::*;

fn check(ev: &PlayerChat) -> Decisions<PlayerChat> {
    if ev.message.contains("secret") {
        return Decisions::new().cancel();
    }
    // `{name}` and `{message}` are filled in by the instance.
    Decisions::new().set_format(Text::plain("[team] {name}: {message}"))
}
# let _ = check;
```

`set_message` changes what was written, `add_recipient` and `remove_recipient` change who sees it (every player by default). The message is plain text: the instance never reads it as markup.

## Commands

A plugin adds commands in `loam.toml` and reacts to `loam:player/command`:

```toml
[plugin.events."loam:player/command"]
react = true

[plugin.named-permissions]
"acme:warp" = 2            # the operator level it needs; the admin can change it

[plugin.commands.warp]
description = "Goes to a place"
permission = "acme:warp"   # leave out for everyone
syntax = ["<place:red|blue>", "<n:int(1..3)> <who:player>"]
```

A syntax is words and `<name:kind>` arguments. The kinds are `word`, `text` (the rest of the line, last), `int`, `int(min..max)`, `bool`, `player`, `players`, `position` and a list of words such as `red|blue`. The host checks the line against them, completes it for the client and shows the command only to players whose level is high enough.

React with `#[loam::react("loam:player/command")]` on a `&Reaction<PlayerCommand>`.

`name()` is the first word and `args()` the others, as typed. `ctx.has_permission(player, "acme:warp")` (permission `host:clients/read`) checks a named permission elsewhere. A plugin that sets `cancel` in `decide` can stop any command.

## Plugin-defined events

A plugin defines an event in its manifest and raises it with `ctx.raise("acme:shop/opened", bytes)`. Other plugins subscribe with the same `on` attribute. See the [events guide for admins](../events.md) for how the host orders decisions.
