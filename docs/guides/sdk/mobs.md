# Mobs of your own

Preview: this API can still change.

A mob of a plugin is an entity that the plugin spawned and runs. It looks like a vanilla type; what it does is the plugin's code. The [worm example](../../../test/plugins/worm) is a working one: it walks to the nearest player around walls and lava, wanders, and goes away when nobody is near. More worms come by themselves in the dark.

| Part | Call | Permission |
|---|---|---|
| Spawn and remove | `ctx.spawn_entity` or, with [a body](#a-body), `ctx.spawn_mob`; `ctx.remove_entity` ([entities](data.md#entities-of-a-plugin)) | `host:entities/write` |
| Where it is | `ctx.entities`, all mobs of a world in one call | `host:entities/read` |
| What it sees | `ctx.sense` ([sensing](data.md#sense-what-is-near)) | `host:sensors/read` |
| What it hears | `ctx.set_listeners` ([vibrations](data.md#hear-vibrations)) | `host:vibrations/read` |
| How it gets there | `ctx.find_paths` ([paths](data.md#find-paths)), then `orewyn::mobs::Walk` | `host:paths/find` |
| Movement | `ctx.drive_mobs` | `host:entities/write` |
| What it chooses | `orewyn::mobs::goals` or `orewyn::mobs::brain` | none: they run in the plugin |

A world moves mobs only when its config names `physics = "vanilla:physics"`, and only the types that walk in vanilla, the allay, the bee and the parrot, which also fly, the fish (cod, salmon, tropical fish and pufferfish), which swim, the axolotl and the drowned, which swim and walk, the strider, which also walks on lava, the dolphin, which swims and leaps, the guardians, turtles, frogs, tadpoles and nautiluses, which [swim](mob-providers.md#guardians-turtles-frogs-tadpoles-and-nautiluses), and the ghast, happy ghast, phantom, vex, blaze, breeze, Wither and ender dragon, which go through the air [in their own way](#other-fliers). The armour stand stays where it is put. A spider and a cave spider also climb any wall that their drive runs them into, and clients see them climb. Cobwebs do not slow them.

## A body

A mob that `ctx.spawn_entity` spawns is only seen. `ctx.spawn_mob` gives it a body that the core runs by the rules of vanilla's mobs, with no code of yours: weapons, arrows, fire, falls and potions hurt it, it dies and drops its loot table, a lead holds it, an empty hand gets on it, a dispenser dresses it, and it keeps its health, effects, gear and leash when its chunk unloads and after a restart. Fire and falls need a type that walks in a world with `physics = "vanilla:physics"`. Its mind stays yours: no vanilla behaviour acts on it, and it does not burn in the sun.

```rust
use orewyn::prelude::*;

fn brute(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    let loot = Some("minecraft:entities/zombie");
    ctx.spawn_mob(world, 1, "zombie", [0.5, 64.0, 0.5], [0.0, 0.0], 60.0, loot)
}
```

`ctx.entities` gives its health. Hear and change what happens with these events; each names the mob by your plugin and number:

| What | Event |
|---|---|
| A hit | `orewyn:world/entity-damage`: lower, raise or cancel it |
| Its death | `orewyn:world/entity-death`: who killed it, change the drops and experience, or cancel it |
| A lead | `orewyn:player/leash-entity` and `unleash-entity`: cancel |
| A rider | `orewyn:player/interact-entity`: cancel it to use the click yourself; `orewyn:player/mount` and `dismount` tell of getting on and off |

A rider does not steer. A mob that a `[plugin.spawns]` rule brings has no body.

## Choose

The engine is the one of vanilla mobs ([AI design](../../design/ai.md#goals-and-brains)). A goal says whether it can start and what it does; a `GoalSelector` runs them by priority, and goals that share a flag do not run together. `C`, what a goal sees and changes, is your own type. Tick the selector with `tick` when `is_full_tick(age, number)` and with `tick_running` otherwise, as vanilla does.

```rust
use orewyn::mobs::goals::{Flag, Flags, Goal, GoalSelector};

struct Mind {
    player: Option<[f64; 3]>,
    wants: Option<[f64; 3]>,
}

struct Chase;

impl Goal<Mind> for Chase {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }
    fn can_use(&mut self, mind: &mut Mind) -> bool {
        mind.player.is_some()
    }
    fn tick(&mut self, mind: &mut Mind) {
        mind.wants = mind.player;
    }
}

let mut goals = GoalSelector::default();
goals.add(1, Chase);
```

`orewyn::mobs::brain` has memories, sensors, activities and schedules, for a mob whose behaviour depends on what it remembers. Both need a seeded random source for each mob, `orewyn::mobs::TickRandom`, so that a replay gives the same result.

## Move

`Walk::new(&path)` follows one path as vanilla's move control does. In every tick, `steer(position, width, speed)` gives the yaw and the `Drive` towards the next node, with a jump below a step; it answers `None` once the path is walked. Send the drives of all mobs with one `ctx.drive_mobs`. A drive holds until the next one, so stop a mob with `Drive::default()`. `side`, `ahead`, `speed` and `flight` are at most `MAX_DRIVE`; `speed` is vanilla's movement speed attribute, 0.25 for a silverfish. `block_of(position)` is the block to ask a path to.

## Fly and swim

A bee, an allay or a parrot flies when its drive has a `flight`: the vertical input, with no gravity. `Drive::HOVER` keeps it where it is; a drive with `flight: None`, such as `Drive::default()`, lets it fall. An allay that nothing drives stays where it is. Ask for a path with `PathMode::Fly` and follow it with `walk.fly(position, width, speed)`, which moves it as the vanilla bee moves: up or down to the next node, and never jumping. The speed of a bee is 0.6 in the air and 0.3 on the ground, and that of a parrot 0.4 and 0.2. A type that neither flies nor swims ignores `flight` and walks.

A fish, an axolotl or a dolphin swims the same way. Its `flight` is what it adds to its speed upwards while it is in water: ask for a path with `PathMode::Swim` (set `in_water` on the query), follow it with `walk.swim(position, width, speed)`, and stay with `Drive::AFLOAT`, which holds it up against its own sinking. Vanilla's fish swim at 0.7 and ease to it by an eighth each tick. Out of water a fish falls, and suffocates.

### Other fliers

These move by the physics of their vanilla type. `side`, `ahead` and `flight` are the inputs that each takes in its own way, and `walk.fly` with `PathMode::Fly` suits the first three rows.

| Type | Air | `flight` | Nothing drives it |
|---|---|---|---|
| `ghast`, `happy_ghast`, `phantom` | No gravity. A full input adds 0.02, 0.083 and 0.2 blocks a tick to the speed, and the air takes 9 % of it | Input up or down | Stays and slows down |
| `vex` | No gravity, and goes through blocks, which do not smother it. A full input adds 0.05 | Input up or down | Stays and slows down |
| `wither` | As a bee, and it loses 40 % of its speed up and down each tick | Input up or down | Falls slowly |
| `ender_dragon` | No gravity, and goes through blocks and fluids. A full input adds 0.06 | Input up or down | Stays and slows down |
| `blaze` | Walks and falls slowly | None: it rises by a [`Jet::Push`](mob-providers.md) of its mind, in vanilla up by 0.3 of what is left to 0.3 | Falls slowly |
| `breeze` | Walks and jumps | None: a long jump is a `Jet::Push` from the ground | Falls |

None of them is hurt by a fall. The Wither shows its blue start with the look `invulnerable`, the ticks left of 220. `heads` in its [`MobAction`](mob-providers.md#the-heads-of-the-wither) turns its heads.

```rust
use orewyn::mobs::{Drive, MobDrive, Walk};
use orewyn::prelude::*;

fn fly(ctx: &mut Ctx, world: WorldHandle, walk: &mut Walk) -> Result<(), Error> {
    if let Some(bee) = ctx.entity(world, 1)? {
        let (yaw, drive) = walk
            .fly(bee.position, 0.7, 0.6)
            .unwrap_or((bee.rotation.yaw, Drive::HOVER));
        ctx.drive_mobs(world, &[MobDrive { number: 1, yaw, drive }])?;
    }
    Ok(())
}
# let _ = fly;
```

```rust
use orewyn::mobs::{Drive, MobDrive, Walk};
use orewyn::prelude::*;

fn step(ctx: &mut Ctx, world: WorldHandle, walk: &mut Walk) -> Result<(), Error> {
    if let Some(state) = ctx.entity(world, 1)? {
        let (yaw, drive) = walk
            .steer(state.position, 0.4, 0.25)
            .unwrap_or((state.rotation.yaw, Drive::default()));
        ctx.drive_mobs(world, &[MobDrive { number: 1, yaw, drive }])?;
    }
    Ok(())
}
# let _ = step;
```

## Many mobs

`ctx.entities(world)` reads all your entities of a world in one call, by number: place, velocity, on ground, health and components. With `drive_mobs` a tick costs two calls for any number of mobs.

```rust
use orewyn::mobs::{Drive, MobDrive};
use orewyn::prelude::*;

fn stop_the_hurt(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    let drives: Vec<MobDrive> = ctx
        .entities(world)?
        .into_iter()
        .filter(|mob| mob.health.is_some_and(|health| health < 5.0))
        .map(|mob| MobDrive { number: mob.number, yaw: mob.rotation.yaw, drive: Drive::default() })
        .collect();
    ctx.drive_mobs(world, &drives)
}
# let _ = stop_the_hurt;
```

A plugin has at most `plugin-limits.entities` entities over all worlds, 1,024 unless the admin sets another number in the instance's config. A spawn over it is an error, and your spawn rules spawn no more. To run the mobs of a busy world, ask the admin for more; the caps of a world with one player add up to 130. `health` is what hits left of the mob, else that of its type, and `None` for a type that vanilla mobs here have no health for. Plugin mobs cannot be hurt yet.

## Keep the cost flat

- One call of each kind for all mobs in a tick, never one for each mob: `entities`, `sense`, `find_paths`, `drive_mobs`.
- Spread thinking over ticks by the mob's number. Vanilla's sensors run every 20 ticks.

## Spawn by themselves

A mob can appear as vanilla mobs do ([spawning](../../design/ai.md#spawning)). Declare rules in `orewyn.toml` by the vanilla type that the mob looks like: `[plugin.spawns.<type>]` for one, `[[plugin.spawns.<type>]]` for each of several. It needs `host:entities/write`, and at most 256 rules.

```toml
[plugin.spawns.silverfish]
category = "monster"
biomes = ["#minecraft:is_overworld", "minecraft:desert"]
light = [0, 7]
weight = 10
group = [1, 2]

# A second look of one type: a zombie of deep stone, and one of fortresses.
[[plugin.spawns.zombie]]
category = "monster"
biomes = ["#minecraft:is_overworld"]
blocks = ["#minecraft:base_stone_overworld"]
height = [-64, 0]
sky-light = [0, 0]

[[plugin.spawns.zombie]]
category = "monster"
structures = ["minecraft:fortress"]
block-light = [0, 0]

[plugin.events."orewyn:world/entity-spawned"]
[plugin.events."orewyn:world/entity-removed"]
```

| Key | Meaning | Default |
|---|---|---|
| `category` | `monster`, `creature`, `ambient`, `axolotls`, `underground_water_creature`, `water_creature` or `water_ambient`: the caps it counts towards | required |
| `biomes` | Names, and tags with `#`, of the biomes whose list it joins | none; this or `structures` is required |
| `structures` | Names of the structures whose list it joins | none |
| `blocks` | Names, and tags with `#`, of the block below its feet | any that the type stands on |
| `height` | The least and most block height of its feet | any |
| `light` | The least and most light, with the sky dimmed by the time of day | `[0, 15]` |
| `sky-light` | The least and most light from the sky, whatever the time of day | `[0, 15]` |
| `block-light` | The least and most light from blocks | `[0, 15]` |
| `weight` | Its weight against the other entries of the list | 100 |
| `group` | The least and most that appear together, up to 16 | `[1, 1]` |

The type, here `silverfish` or `zombie`, is any living vanilla type but `player`, also ones that vanilla never spawns, such as `villager` or `iron_golem`. It gives the body, the placement and the blocks it may stand on. A world spawns mobs only when it moves by `vanilla:physics` and the game rule `spawn_mobs` is on.

Inside a structure with its own list for a category (outpost, fortress, monument, swamp hut, ancient city, trial chambers), that list replaces the biome's, and only rules that name the structure join it. In any other structure, such as `minecraft:igloo`, a rule that names it joins the biome's list within its pieces.

Each mob that the cycle makes is an entity of the plugin with a number from 2^31 up, so keep your own numbers below that. Take it in from the spawned event, and drop it at the removed event. Both events also name the entities of other plugins: `ctx.entity` answers only for your own.

```rust
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Herd {
    mobs: Vec<u32>,
}

#[orewyn::handlers]
impl Herd {
    #[orewyn::on_world("orewyn:world/entity-spawned")]
    fn spawned(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let (Some(entity), Ok(world)) = (&event.entity, ctx.world(&event.world)) else {
            return;
        };
        if matches!(ctx.entity(world, entity.number), Ok(Some(_))) {
            self.mobs.push(entity.number);
        }
    }
}
```

A structure template that holds a mob of that type, such as the villager in the basement of an igloo, spawns yours in its place when its chunk is generated, also with `spawn_mobs` off. That mob stays: it does not despawn or count towards a cap, and the other keys of the rule do not apply to it. A rule with a `height` below the world, such as `[-4096, -4096]`, gives your plugin only the mobs of structures ([ADR-0277](../../adr/ADR-0277-plugin-mobs-of-structure-templates.md)).

The cycle despawns its mobs by their category: all but `creature` go far from players. Mobs that you spawn yourself are never counted or despawned; to do it as a vanilla monster does, sense with `follow_range` 128 and remove a mob whose `players` list is empty, as the worm does.

## Test

A scenario runs your mob in an [arena](testing.md#test-a-mob-in-the-arena): a flat floor where you build walls, make the mob with your command and assert where it got to and by when. The worm example's `tests/scenario.rs` shows the worm walking around a wall to a player.
