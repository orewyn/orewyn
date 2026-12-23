# Flat world

A world generator for flat worlds: one layer of bedrock at the bottom of the world with stone
above it, up to y 62 in the overworld. It works in the overworld, the Nether and the End.

| Plugin ID | Permission |
|---|---|
| `example:flat` | `host:blocks/read` |

## Install

From the repository root:

```sh
cargo xtask plugins
cp plugins/target/packages/orewyn_example_flat.wasm /path/to/instance/plugins/
```

## Configure

Name the generator on a world:

```toml
[worlds]
default = "orewyn:flat"

[worlds."orewyn:flat"]
generator = "example:flat"
lighting  = "vanilla:lighting"
physics   = "vanilla:physics"
game-mode = "creative"

# Only needed with `approve-all-permissions = false`.
[plugins."example:flat"]
permissions = { approved = ["host:blocks/read"] }
```

Players spawn at `0.5, 63, 0.5`, which is on the ground of an overworld. The ground of another
dimension type is at a different height, so set `spawn = [x, y, z]` on such a world.

Without `storage` and `path` the world is kept in memory only. The
[worlds guide](../../../docs/guides/worlds.md) shows how to save it.

The plugin has no settings.
