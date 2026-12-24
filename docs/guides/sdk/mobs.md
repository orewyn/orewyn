# Mobs of your own

Preview: this API changes before 0.7.3.

A mob of a plugin is an entity that the plugin spawned and runs. It looks like a vanilla type; what it does is the plugin's code. `cargo orewyn new my-mob --template mob` gives a working one, the worm: it walks to the nearest player around walls and lava, wanders, and goes away when nobody is near.

| Part | Call | Permission |
|---|---|---|
| Spawn and remove | `ctx.spawn_entity`, `ctx.remove_entity` ([entities](data.md#entities-of-a-plugin)) | `host:entities/write` |
| Where it is | `ctx.entity` | `host:entities/read` |
| What it sees | `ctx.sense` ([sensing](data.md#sense-what-is-near)) | `host:sensors/read` |
| How it gets there | `ctx.find_paths` ([paths](data.md#find-paths)), then `orewyn::mobs::Walk` | `host:paths/find` |
| Movement | `ctx.drive_mobs` | `host:entities/write` |
| What it chooses | `orewyn::mobs::goals` or `orewyn::mobs::brain` | none: they run in the plugin |

A world moves mobs only when its config names `physics = "vanilla:physics"`, and only the types that walk in vanilla. Types that fly or swim stay where they are put.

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

`Walk::new(&path)` follows one path as vanilla's move control does. In every tick, `steer(position, width, speed)` gives the yaw and the `Drive` towards the next node, with a jump below a step; it answers `None` once the path is walked. Send the drives of all mobs with one `ctx.drive_mobs`. A drive holds until the next one, so stop a mob with `Drive::default()`. `side`, `ahead` and `speed` are at most `MAX_DRIVE`; `speed` is vanilla's movement speed attribute, 0.25 for a silverfish. `block_of(position)` is the block to ask a path to.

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

## Spawning and despawning

A plugin spawns its mobs itself; vanilla's spawn cycle neither counts nor despawns them ([spawning](../../design/ai.md#spawning)). To despawn as a vanilla monster does, sense with `follow_range` 128 and remove a mob whose `players` list is empty, as the worm does.

## Test

A scenario sees what the players see, so assert on what the mob tells them ([testing](testing.md)). The worm's walk around a wall is held by `crates/orewyn/tests/it/mobs.rs`, which watches it as a client.
