# mob template

Preview: this API changes before 0.7.3.

A mob of your own: a worm that looks like a silverfish. It walks to the nearest player within 16 blocks, around walls and lava, wanders when there is none, and goes away when no player is within 128 blocks. More worms come by themselves in the dark, by the spawn rules in `orewyn.toml`. It shows goals, sensors, paths and steering from `orewyn::mobs`.

Declares: world scope.

```
cargo orewyn build      # the package is target/orewyn/<name>.wasm
cargo orewyn test       # builds, then runs tests/ with the harness
cp target/orewyn/<name>.wasm <instance>/plugins/   # install it
```

Try it with `/worm <x> <y> <z>` in the world `orewyn:world`, which needs `physics = "vanilla:physics"` for the worm to move. `src/worm.rs` is the mob and `src/lib.rs` runs all of them. Start there and in `orewyn.toml`; the [mobs guide](../../docs/guides/sdk/mobs.md) walks through it.
