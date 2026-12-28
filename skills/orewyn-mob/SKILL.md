---
name: orewyn-mob
description: Use when an orewyn plugin makes a mob of its own: an entity that walks, finds its way, sees players and chooses what to do with goals or a brain, through orewyn::mobs.
---
Preview: this API can still change.

# Make a mob

A mob is an entity that the plugin spawned and runs. It looks like a vanilla type that walks. Guide: [docs/guides/sdk/mobs.md](../../docs/guides/sdk/mobs.md).

Start from the template: `cargo orewyn new my-mob --template mob`. Its `src/worm.rs` is the mob, `src/lib.rs` runs all of them.

## Steps

1. Ask for the permissions, and declare a query: a system runs only for a plugin that has one.

```toml manifest
[[plugin]]
id = "acme:herd"
version = "0.1.0"

[plugin.permissions]
request = [
    "host:entities/read",
    "host:entities/write",
    "host:paths/find",
    "host:players/read",
    "host:worlds/read",
]

[plugin.queries.players]
read = ["host:player/profile"]
```

2. Spawn with `ctx.spawn_entity`, and keep your number for each mob. To let players hurt, lead and ride it, spawn with `ctx.spawn_mob(world, number, kind, position, rotation, health, loot)` instead (`loot` names a loot table, or `None`): the core then runs its body (damage, effects, death and loot, leads, one rider, dispensed armour, saving), and `orewyn:world/entity-damage`, `entity-death`, `orewyn:player/leash-entity`, `interact-entity` and `mount` let you hear and change it.
3. Every tick, read all mobs of a world with one `ctx.entities` and send all drives in one `ctx.drive_mobs`. A plugin has at most `plugin-limits.entities` mobs (1024 unless the admin raises it).
4. Every few ticks, ask `ctx.sense` and `ctx.find_paths` once for all mobs, spread over ticks by number.
   A mob that hears, such as a warden, has a `Listener::mob` set with `ctx.set_listeners` and reacts at `#[orewyn::heard]` (`host:vibrations/read`).
5. Follow a path with `orewyn::mobs::Walk`: `steer(position, width, speed)` gives the yaw and the `Drive`, `None` at the end.
6. Choose with `orewyn::mobs::goals::GoalSelector` or `orewyn::mobs::brain::Brain`; seed `orewyn::mobs::TickRandom` for each mob.

```rust,ignore
// skills/orewyn-mob/examples/herd/src/lib.rs
let step = pig
    .walk
    .as_mut()
    .and_then(|w| w.steer(state.position.into(), WIDTH, SPEED));
```

## Traps

- `orewyn::mobs` is for mobs that your plugin owns. To run all mobs of a world, provide `orewyn:mobs/api` instead (guide `mob-providers.md`); vanilla mobs need `mobs = "vanilla:mobs"` on the world.

- Without `physics = "vanilla:physics"` on the world, no mob moves. A type that flies or swims does not move either, but for the bee and the parrot, which also fly, the fish (cod, salmon, tropical fish, pufferfish), the axolotl, which swims as a fish does and walks on land, and the strider, which also walks on lava (its drive is that of any walker; a path does not lead over lava).
- A bee or a parrot (0.4 in the air) flies only while its drive has a `flight`: follow a `PathMode::Fly` path with `walk.fly(position, width, speed)` (0.6 in the air), and hover with `Drive::HOVER`. `Drive::default()` lets it fall. A fish follows a `PathMode::Swim` path with `walk.swim(position, width, 0.7)` and stays with `Drive::AFLOAT`. A `Drive` written field by field needs `flight: None` or `..Drive::default()`.
- A new entity is there from the next tick.
- A mob from `spawn_entity` or a `[plugin.spawns]` rule has no health: a blow does nothing. A player gets on a mob with a body by using it with an empty hand: cancel `interact-entity` if the click means something else.
- Do not teleport a mob to walk it: it would pass through walls.
- Mobs that you spawn are outside vanilla's spawn cycle. Despawn them yourself: sense with `follow_range` 128 and remove a mob with no `players`.
- Mobs that should appear by themselves go in `[plugin.spawns.<type>]`, or `[[plugin.spawns.<type>]]` for several rules (category, biomes and/or structures, blocks, height, light, sky-light, block-light, weight, group), not in a tick that spawns them. The type is any living vanilla type, also villagers and golems. Take them in at `orewyn:world/entity-spawned`; their numbers start at 2^31. The cycle despawns them. A structure template that holds a mob of that type spawns yours at generation, and that one stays. Inside a structure with its own spawn list (fortress, monument, swamp hut, outpost, ancient city, trial chambers) only rules that name it in `structures` appear.
- Mobs kept in memory stand still after a reload unless you keep their numbers (`orewyn-reload`).

## Does not cover

Events, decisions and components: `orewyn-game-logic`. Tests: `orewyn-testing`, whose arena shows where a mob walks and by when.
