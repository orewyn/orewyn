# Mob Arena

The Sunken Colosseum, an arena world that is baked into the plugin: a sand floor of radius 18, a
weathered wall with a mob gate at each compass point, three tiers of seats and a balcony for
spectators.

The plugin is the world only. The game (waves of mobs that players fight) waits until a plugin
can spawn mobs.

| Plugin ID | Permission |
|---|---|
| `example:mob-arena` | `host:blocks/read` |

## Install

From the repository root:

```sh
cargo xtask extract-data   # once
cargo xtask plugins
cp plugins/target/packages/orewyn_example_mob_arena.wasm /path/to/instance/plugins/
```

## Configure

Name the generator on a world:

```toml
[worlds]
default = "orewyn:arena"

[worlds."orewyn:arena"]
generator = "example:mob-arena"
lighting  = "vanilla:lighting"
physics   = "vanilla:physics"
game-mode = "adventure"
spawn     = [0.5, 73.0, 22.5]

# Only needed with `approve-all-permissions = false`.
[plugins."example:mob-arena"]
permissions = { approved = ["host:blocks/read"] }
```

`spawn` above is the spectator balcony. The plugin has no settings.

## Working on it

| File | What it holds |
|---|---|
| `src/arena.rs` | The spawn point, the gate positions and the order the parts are painted in |
| `src/arena/ground.rs` | The floor and the four pillars |
| `src/arena/walls.rs` | The wall, seats, gates and balcony |
| `src/lib.rs` | The `orewyn:world-gen/api` generator |

`cargo orewyn test` in this folder checks the layout (every gate can be walked to, and nobody can
walk out) and that a player receives the world.
