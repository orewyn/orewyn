# Worlds

Preview: this API can still change.

A plugin is on for the whole instance or off. That one copy gets the events, rows and calls of every world, temporary ones included. Events and rows say which world they are from.

## Choose worlds in the plugin

A plugin that is meant for some worlds checks the world itself. If the admin should choose, give the plugin a setting of its own. This handler reads `arenas` from the plugin's [`config.toml`](../plugins.md#plugin-folders), such as `arenas = ["orewyn:arena"]`. Without the key, every world counts.

```rust
use orewyn::prelude::*;
# struct Arena;
# #[orewyn::handlers]
# impl Arena {
#[orewyn::on_world("orewyn:world/player-entered")]
fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
    let wanted = ctx
        .setting("arenas")
        .is_none_or(|list| list.split(',').any(|world| world == event.world));
    if wanted {
        let _ = ctx.tell(event.player, "Welcome to the arena.");
    }
}
# }
```

The crate needs the `world-plugin` or `stateful-world-plugin` feature. The manifest needs `[plugin.events."orewyn:world/player-entered"]` and the permissions `host:settings/read` and `host:players/message`. A world event has the name in `event.world`, and a [reaction](events.md#reactions-and-world-events) has it in `world`.

## Keep state for each world

State in the plugin's memory serves all worlds. When it belongs to one world, keep it by that world: a map with the world as the key, or a [component](data.md) on the player or entity, which the host keeps. A plugin that holds one counter for "the game" shares it with every world.

A plugin that runs a match in each copy of a template keeps the state of each match the same way. Remove the state of a world on `orewyn:world/unloaded`, and reset it on `orewyn:world/reset`: a reset restores blocks, not plugin memory.

## Calls and limits

The memory limit and the call deadline of a plugin are for all its worlds together ([limits](limits.md)). Do the work of one call for the worlds that changed, not for every world. [The tick event](events.md#the-tick) is one for the plugin, not one for each world.

## Timers

A [timer](events.md#timers) belongs to the plugin, not to a world. Put the world, player or entity that it is about into its name.
