# Mobs of your own

Preview: this API changes before 0.7.3.

A mob of a plugin is an entity that the plugin spawned and runs. It looks like a vanilla type; what it does is the plugin's code. `cargo orewyn new my-mob --template mob` gives a working one, the worm: it walks to the nearest player around walls and lava, wanders, and goes away when nobody is near. More worms come by themselves in the dark.

| Part | Call | Permission |
|---|---|---|
| Spawn and remove | `ctx.spawn_entity`, `ctx.remove_entity` ([entities](data.md#entities-of-a-plugin)) | `host:entities/write` |
| Where it is | `ctx.entity` | `host:entities/read` |
| What it sees | `ctx.sense` ([sensing](data.md#sense-what-is-near)) | `host:sensors/read` |
| How it gets there | `ctx.find_paths` ([paths](data.md#find-paths)), then `orewyn::mobs::Walk` | `host:paths/find` |
| Movement | `ctx.drive_mobs` | `host:entities/write` |
| What it chooses | `orewyn::mobs::goals` or `orewyn::mobs::brain` | none: they run in the plugin |

A world moves mobs only when its config names `physics = "vanilla:physics"`, and only the types that walk in vanilla, the bee, which also flies, and the fish (cod, salmon, tropical fish and pufferfish), which swim. Other types that fly or swim stay where they are put.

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

`orewyn::mobs::brain` has memories, sensors, activities and schedules, for a mob whose behaviour depends on what it remembers. Both need a seeded random source for each mob, `orewyn::mobs::TickRandom`, so that a replay and every scope agree.

## Move

`Walk::new(&path)` follows one path as vanilla's move control does. In every tick, `steer(position, width, speed)` gives the yaw and the `Drive` towards the next node, with a jump below a step; it answers `None` once the path is walked. Send the drives of all mobs with one `ctx.drive_mobs`. A drive holds until the next one, so stop a mob with `Drive::default()`. `side`, `ahead`, `speed` and `flight` are at most `MAX_DRIVE`; `speed` is vanilla's movement speed attribute, 0.25 for a silverfish. `block_of(position)` is the block to ask a path to.

## Fly and swim

A bee flies when its drive has a `flight`: the vertical input, with no gravity. `Drive::HOVER` keeps it where it is; a drive with `flight: None`, such as `Drive::default()`, lets it fall. Ask for a path with `PathMode::Fly` and follow it with `walk.fly(position, width, speed)`, which moves it as the vanilla bee moves: up or down to the next node, and never jumping. The speed of a bee is 0.6 in the air and 0.3 on the ground. A type that neither flies nor swims ignores `flight` and walks.

A fish swims the same way. Its `flight` is what it adds to its speed upwards while it is in water: ask for a path with `PathMode::Swim` (set `in_water` on the query), follow it with `walk.swim(position, width, speed)`, and stay with `Drive::AFLOAT`, which holds it up against its own sinking. Vanilla's fish swim at 0.7 and ease to it by an eighth each tick. Out of water a fish falls, and suffocates.

```rust
use orewyn::mobs::{Drive, MobDrive, Walk};
use orewyn::prelude::*;

fn fly(ctx: &mut Ctx, world: WorldHandle, walk: &mut Walk) -> Result<(), Error> {
    if let Some(bee) = ctx.entity(world, 1)? {
        let (yaw, drive) = walk
            .fly(bee.position, 0.7, 0.6)
            .unwrap_or((bee.rotation[0], Drive::HOVER));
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
            .unwrap_or((state.rotation[0], Drive::default()));
        ctx.drive_mobs(world, &[MobDrive { number: 1, yaw, drive }])?;
    }
    Ok(())
}
# let _ = step;
```

## Keep the cost flat

- One call of each kind for all mobs in a tick, never one for each mob: `sense`, `find_paths`, `drive_mobs`.
- Spread thinking over ticks by the mob's number. Vanilla's sensors run every 20 ticks.
- A system (`#[orewyn::tick]`) runs only for a plugin whose manifest declares a query.

## Spawn by themselves

A mob can appear as vanilla mobs do ([spawning](../../design/ai.md#spawning)). Declare it in `orewyn.toml`, once for each vanilla type that the plugin's mobs look like. It needs `host:entities/write`, and at most 16 types.

```toml
[plugin.spawns.silverfish]
category = "monster"
biomes = ["#minecraft:is_overworld", "minecraft:desert"]
light = [0, 7]
weight = 10
group = [1, 2]

[plugin.events."orewyn:world/entity-spawned"]
[plugin.events."orewyn:world/entity-removed"]
```

| Key | Meaning | Default |
|---|---|---|
| `category` | `monster`, `creature`, `ambient`, `axolotls`, `underground_water_creature`, `water_creature` or `water_ambient`: the caps it counts towards | required |
| `biomes` | Names, and tags with `#` | required |
| `light` | The least and most light, with the sky dimmed by the time of day | `[0, 15]` |
| `weight` | Its weight against the other entries of the biome's list | 100 |
| `group` | The least and most that appear together, up to 16 | `[1, 1]` |

The type, here `silverfish`, gives the body, the placement and the blocks it may stand on. A world spawns mobs only when it moves by `vanilla:physics` and the game rule `spawn_mobs` is on.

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

A structure template that holds a mob of that type, such as the villager in the basement of an igloo, spawns yours in its place when its chunk is generated, also with `spawn_mobs` off. That mob stays: it does not despawn or count towards a cap, and the other keys of the rule do not apply to it. A rule with `biomes = ["minecraft:the_void"]` gives your plugin only the mobs of structures ([ADR i0209](../../adr/i0209-plugin-mobs-of-structure-templates.md)).

The cycle despawns its mobs by their category: all but `creature` go far from players. Mobs that you spawn yourself are never counted or despawned; to do it as a vanilla monster does, sense with `follow_range` 128 and remove a mob whose `players` list is empty, as the worm does.

## Test

A scenario runs your mob in an [arena](testing.md#test-a-mob-in-the-arena): a flat floor where you build walls, make the mob with your command and assert where it got to and by when. The mob template's `tests/scenario.rs` shows the worm walking around a wall to a player.
