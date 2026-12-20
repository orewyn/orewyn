# Worlds

An instance runs one or more worlds. In 0.0.3 every world is a void world: a name, a spawn point and its players. Chunks, generation and storage come in 0.1.0.

## Configure worlds

```toml
[worlds]
default = "loam:lobby"   # players join this world
max = 64                 # most worlds, persistent and temporary

[worlds."loam:lobby"]
spawn = [0.5, 64.0, 0.5]

[worlds."loam:arena"]
spawn = [0.5, 100.0, 0.5]
```

- A world ID is `namespace:name`, and it is the dimension name that the client sees. The `minecraft` namespace is reserved.
- With no `[worlds]` table the instance has one world, `loam:world`, with the spawn point `[0.5, 64.0, 0.5]`.
- `default` must name a configured world. It can stay empty when only one world is configured.
- The config is refused if it lists more than `max` worlds. The join packet lists the persistent worlds as dimension names.
- Worlds from the config are persistent. A plugin with `host:worlds/manage` creates temporary worlds and unloads them; it cannot unload a persistent world or the default world. Unloading a world first moves its players to the default world.

## Move players

A plugin moves a player with `host:worlds/manage`. The client gets `respawn` with the new dimension name, its position at the new spawn point, the spawn point, and level chunks load start, so it leaves the loading screen at once ([ADR 0035](../adr/0035-respawn-sequence-for-a-world-change.md)). A move never disconnects a player. A move raises `loam:world/player-left` in the old world and `loam:world/player-entered` in the new one.

A world change shows in the client after the tick in which the plugin asked for it. A temporary world and its copies start at the end of the tick that created it.

## Run a plugin in each world

See [plugins](plugins.md#scope-and-worlds): `scope = "world"` and `worlds = [...]` in the plugin's table. An extension with no `worlds` list runs in the default world only.

## Try it

`cargo xtask plugins` builds `plugins/example/lobby`. Copy `plugins/target/packages/loam_example_lobby.wasm` into the plugin folder and use:

```toml
[worlds]
default = "loam:lobby"
[worlds."loam:lobby"]

[plugins."example:lobby"]
scope = "world"
worlds = ["loam:lobby", "example:match-*"]
permissions = { approved = ["host:log/write", "host:worlds/read", "host:worlds/manage", "host:players/message", "host:bus/send"] }

[plugins."example:matches"]
worlds = ["loam:lobby", "example:match-*"]
permissions = { approved = ["host:log/write", "host:worlds/read", "host:worlds/manage", "host:players/message", "host:bus/send"] }
```

A player who joins is greeted with the world and the number of players in it. Two players who join go to a temporary world `example:match-1`, where the lobby copy greets them again. The world unloads when both have left.
