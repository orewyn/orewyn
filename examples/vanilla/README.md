# Vanilla overworld

An online-mode instance on port 25565 with one world: the vanilla overworld, saved as Anvil in `worlds/world`. It is the default world written out, so that you can change one key of it.

```sh
../../target/release/loam-server
```

Set `seed` before the first start to choose the terrain. To open a world that vanilla 26.4.1 saved, copy it first and point `path` at the copy, because Loam writes to the folder that it opens ([worlds](../../docs/guides/worlds.md)). What works and what does not is in the [run guide](../../docs/guides/run.md).
