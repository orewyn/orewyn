//! `/fly <x> <y> <z>` flies a bee along a flying path to a place and lets it hover
//! there, and asks a cow to fly up, which it cannot. `/swim <x> <y> <z>` swims a cod
//! through water the same way. Each tick the plugin tells the one who asked where its
//! animal and the cow are.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::mobs::{Drive, MobDrive, Walk};
use orewyn::paths::{PathAnswer, PathMode, PathQuery};
use orewyn::prelude::*;

const MOB: u32 = 1;
const COW: u32 = 2;
/// The flying speed of a bee, and the swimming speed of a cod.
const SPEEDS: [f32; 2] = [0.6, 0.7];

#[orewyn::plugin]
#[derive(Default)]
struct Flyer {
    run: Option<Run>,
}

struct Run {
    world: WorldHandle,
    /// It swims a cod; else it flies a bee.
    swims: bool,
    owner: PlayerHandle,
    target: [i32; 3],
    asked: bool,
    walk: Option<Walk>,
}

#[orewyn::handlers]
impl Flyer {
    #[orewyn::command("fly <x:int> <y:int> <z:int>")]
    fn fly(&mut self, ctx: &mut Ctx, cmd: &Command, x: i32, y: i32, z: i32) -> Result<(), Error> {
        self.start(ctx, cmd, false, [x, y, z])
    }

    #[orewyn::command("swim <x:int> <y:int> <z:int>")]
    fn swim(&mut self, ctx: &mut Ctx, cmd: &Command, x: i32, y: i32, z: i32) -> Result<(), Error> {
        self.start(ctx, cmd, true, [x, y, z])
    }

    #[orewyn::tick]
    fn tick(&mut self, ctx: &mut Ctx) {
        if let Err(e) = self.step(ctx) {
            ctx.warn(e.message());
        }
    }

    #[orewyn::pathed]
    fn pathed(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<PathAnswer>>) {
        let Some(run) = &mut self.run else {
            return;
        };
        let first = reply.result.iter().flatten().next();
        let Some(path) = first.and_then(|a| a.path.as_ref()) else {
            let _ = ctx.tell(run.owner, "no path");
            return;
        };
        run.walk = Some(Walk::new(path));
        let nodes: Vec<String> = path
            .nodes
            .iter()
            .map(|[x, y, z]| format!("{x},{y},{z}"))
            .collect();
        let _ = ctx.tell(run.owner, &format!("path {}", nodes.join(" ")));
    }
}

impl Flyer {
    fn start(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        swims: bool,
        target: [i32; 3],
    ) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        if swims {
            ctx.spawn_entity(world, MOB, "cod", [6.5, 60.0, 0.5], [0.0; 2])?;
        } else {
            ctx.spawn_entity(world, MOB, "bee", [6.5, 66.0, 0.5], [0.0; 2])?;
            ctx.spawn_entity(world, COW, "cow", [6.5, 63.0, 4.5], [0.0; 2])?;
        }
        // In the call that spawns it, so gravity never has it.
        drive(ctx, world, 0.0, still(swims))?;
        self.run = Some(Run {
            world,
            swims,
            owner: cmd.sender.ok_or_else(|| Error::new("a player runs it"))?,
            target,
            asked: false,
            walk: None,
        });
        Ok(())
    }

    fn step(&mut self, ctx: &mut Ctx) -> Result<(), Error> {
        let Some(run) = &mut self.run else {
            return Ok(());
        };
        let Some(mob) = ctx.entity(run.world, MOB)? else {
            return Ok(());
        };
        if !run.asked {
            let mode = if run.swims {
                PathMode::Swim
            } else {
                PathMode::Fly
            };
            let mut query = PathQuery::new(MOB, mode, mob.position.into(), 0.5, 0.3, run.target);
            query.in_water = run.swims;
            ctx.find_paths(run.world, &[query])?;
            run.asked = true;
        }
        let swims = run.swims;
        let step = run.walk.as_mut().and_then(|w| {
            if swims {
                w.swim(mob.position.into(), 0.5, SPEEDS[1])
            } else {
                w.fly(mob.position.into(), 0.7, SPEEDS[0])
            }
        });
        let (yaw, input) = step.unwrap_or((mob.rotation.yaw, still(swims)));
        drive(ctx, run.world, yaw, input)?;
        let Vec3 { x, y, z } = mob.position;
        let done = run.walk.is_some() && step.is_none();
        let cow = ctx.entity(run.world, COW)?.map_or(63.0, |c| c.position.y);
        ctx.tell(
            run.owner,
            &format!("at {x} {y} {z} {} {done} {cow}", mob.rotation.yaw),
        )
    }
}

/// The drive of an animal with no path.
fn still(swims: bool) -> Drive {
    if swims { Drive::AFLOAT } else { Drive::HOVER }
}

fn drive(ctx: &mut Ctx, world: WorldHandle, yaw: f32, mob: Drive) -> Result<(), Error> {
    // A cow that is told to fly up stays on the floor.
    let cow = Drive {
        flight: Some(1.0),
        ..Drive::default()
    };
    let cow = MobDrive {
        number: COW,
        yaw: 0.0,
        drive: cow,
    };
    let mob = MobDrive {
        number: MOB,
        yaw,
        drive: mob,
    };
    ctx.drive_mobs(world, &[mob, cow])
}
