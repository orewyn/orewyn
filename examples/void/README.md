# Void world

A world table with no `generator`, `storage` or `lighting` is a void world: players appear at `spawn` in empty space, and nothing is generated or saved. It is the smallest instance, and the place to start a lobby that plugins fill ([worlds](../../docs/guides/worlds.md)). For a ready-made lobby with its own island, use [example-plugins](../example-plugins/) instead: copying the lobby package into this config leaves the world void.

```sh
../../target/release/loam-server
```
