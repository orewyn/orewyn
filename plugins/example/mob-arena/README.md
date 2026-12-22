# Mob Arena

The Sunken Colosseum, an arena world that is baked into the plugin: a sand floor of radius 18, a weathered wall with a mob gate at each compass point, three tiers of seats and a balcony for spectators.

The plugin is the world only. The game (waves of mobs that players fight) waits until a plugin can spawn mobs.

## Use it

```sh
cargo xtask extract-data   # once
cargo xtask plugins
```

Copy `plugins/target/packages/loam_example_mob_arena.wasm` into the plugin folder and add a world:

```toml
[worlds]
default = "loam:arena"

[worlds."loam:arena"]
generator = "example:mob-arena"
lighting  = "vanilla:lighting"
physics   = "vanilla:physics"
game-mode = "adventure"
spawn     = [0.5, 73.0, 22.5]
```

## Layout

| File | What it holds |
|---|---|
| `src/arena.rs` | The spawn point, the gate positions and the order the parts are painted in |
| `src/arena/ground.rs` | The floor and the four pillars |
| `src/arena/walls.rs` | The wall, seats, gates and balcony |
| `src/lib.rs` | The `loam:world-gen/api` generator |

`cargo loam test` in this folder checks the layout (every gate can be walked to, and nobody can walk out) and that a player receives the world.
