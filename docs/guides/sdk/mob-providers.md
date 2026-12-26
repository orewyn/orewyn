# Run the mobs of a world

Preview: this API changes before 0.7.3.

A plugin that provides `orewyn:mobs/api` chooses what the mobs of a world do. The bodies, their health, gear, place and saving belong to the instance. Use [`orewyn::mobs`](mobs.md) instead for mobs that your plugin spawns and owns, such as the pet of a minigame.

A world picks its provider:

```toml
[worlds."orewyn:world"]
physics = "vanilla:physics"
mobs = "test:herd"
```

The manifest provides the contract and asks for the blocks and paths that the minds need:

```toml manifest
[[plugin]]
id = "test:herd"
version = "0.1.0"
kind = "foundation"

[plugin.provides]
"orewyn:mobs/api" = "0.1"

[plugin.permissions]
request = ["host:mobs/ground"]
```

## The two functions

- `types(world)` is asked once at load. Answer `orewyn::mob_provider::types` of one `MobType` for each type that you run: its health, food, what tames it, whether it can be leashed. A type that you leave out stands still.
- `think(world, mobs)` is one call for the mobs of a world in one tick. Hand it to `Minds::think`, which gives each mob its `MobMind` and encodes what each does.

`test/plugins/herd` is a small example.

## Minds

A `MobMind` gets the `MobSenses` of its mob and a `MobWorld` for blocks and paths, and returns a `MobAction`. The minds are in your plugin's memory. After a trap the new copy makes them again from the type and seed of each mob, and the mobs stay where they are.

A mind that traps every time is left out: the instance finds it by asking in smaller groups, tries it again after growing waits of up to a minute, and logs an alert. The other mobs go on.
