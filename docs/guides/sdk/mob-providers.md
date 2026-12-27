# Run the mobs of a world

Preview: this API can still change.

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

[plugin.provides]
"orewyn:mobs/api" = "0.1"

[plugin.permissions]
request = ["host:mobs/ground"]
```

## The three functions

- `types(world)` is asked once at load. Answer `orewyn::mob_provider::types` of one `MobType` for each type that you run: its health, food, what tames it, whether it can be leashed. A type that you leave out stands still.
- `spawns(world)` is asked once at load too. Answer `orewyn::mob_provider::spawns` of the [spawn lists](#spawn-lists).
- `think(world, mobs)` is one call for the mobs of a world in one tick. Hand it to `Minds::think`, which gives each mob its `MobMind` and encodes what each does.

`test/plugins/herd` is a small example.

## Spawn lists

In a world that moves by `vanilla:physics`, the spawn cycle reads your lists instead of those of the vanilla data. An empty answer means that no mob spawns by itself, but for the [spawn rules](mobs.md) of plugins' own mobs.

```rust,ignore
use orewyn::chunks::mobs::{ListedMob, SpawnList, SpawnPlace};
use orewyn::chunks::spawning::Category;

let husks = SpawnList {
    place: SpawnPlace::Biome("minecraft:plains".into()),
    category: Category::Monster,
    mobs: vec![ListedMob { kind: "husk".into(), weight: 1, group: (4, 4) }],
};
orewyn::mob_provider::spawns(&[husks])
```

- A biome is `namespace:name` or a tag `#namespace:tag`. Lists of one biome and category add up.
- A structure list replaces the biome's list for its category inside the structure, also when it is empty. `within_pieces` holds it to the pieces; otherwise it holds in the box around them.
- The `Creature` list of a biome also gives the herds of its newly generated chunks, with the biome's chance from the data.
- The core keeps the caps, spawn costs, placement rules and despawning of vanilla. The mobs belong to it, as summoned ones do. A type that the data does not know spawns nothing.
- At most 1,024 lists and 16,384 mobs; a weight is 1 to 10,000 and a group is 1 to 16. The instance does not start with an answer outside these bounds.

## Minds

A `MobMind` gets the `MobSenses` of its mob and a `MobWorld` for blocks and paths, and returns a `MobAction`. The minds are in your plugin's memory. After a trap the new copy makes them again from the type and seed of each mob, and the mobs stay where they are.

A mind that traps every time is left out: the instance finds it by asking in smaller groups, tries it again after growing waits of up to a minute, and logs an alert. The other mobs go on.
