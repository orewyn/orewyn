//! `/pig <x> <y> <z>` makes a pig there that walks to the middle of the world.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::mobs::{Drive, MobDrive, Walk};
use orewyn::paths::{PathAnswer, PathMode, PathQuery};
use orewyn::prelude::*;

const WIDTH: f32 = 0.9;
const HEIGHT: f32 = 0.9;
const SPEED: f32 = 0.25;
const HOME: [i32; 3] = [0, 64, 0];

struct Pig {
    number: u32,
    owner: PlayerHandle,
    walk: Option<Walk>,
    asked: bool,
}

#[orewyn::plugin]
#[derive(Default)]
struct Herd {
    world: Option<WorldHandle>,
    pigs: Vec<Pig>,
}

#[orewyn::handlers]
impl Herd {
    #[orewyn::command("pig <x:int> <y:int> <z:int>", needs_player)]
    fn pig(&mut self, ctx: &mut Ctx, cmd: &Command, x: i32, y: i32, z: i32) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let number = u32::try_from(self.pigs.len()).unwrap_or(0) + 1;
        let at = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
        ctx.spawn_entity(world, number, "pig", at, [0.0; 2])?;
        self.world = Some(world);
        self.pigs.push(Pig {
            number,
            owner: cmd.player()?,
            walk: None,
            asked: false,
        });
        ctx.tell(cmd.player()?, "A pig.")
    }

    #[orewyn::tick]
    fn walk(&mut self, ctx: &mut Ctx) {
        let Some(world) = self.world else {
            return;
        };
        let (mut drives, mut paths) = (Vec::new(), Vec::new());
        for pig in &mut self.pigs {
            let Ok(Some(state)) = ctx.entity(world, pig.number) else {
                continue;
            };
            if !pig.asked {
                pig.asked = true;
                paths.push(PathQuery::new(
                    pig.number,
                    PathMode::Walk,
                    state.position.into(),
                    WIDTH,
                    HEIGHT,
                    HOME,
                ));
            }
            let step = pig
                .walk
                .as_mut()
                .and_then(|w| w.steer(state.position.into(), WIDTH, SPEED));
            let (yaw, drive) = step.unwrap_or((state.rotation.yaw, Drive::default()));
            drives.push(MobDrive {
                number: pig.number,
                yaw,
                drive,
            });
        }
        if let Err(e) = ctx.drive_mobs(world, &drives) {
            ctx.warn(e.message());
        }
        if !paths.is_empty()
            && let Err(e) = ctx.find_paths(world, &paths)
        {
            ctx.warn(e.message());
        }
    }

    #[orewyn::pathed]
    fn pathed(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<PathAnswer>>) {
        for answer in reply.result.iter().flatten() {
            let Some(pig) = self.pigs.iter_mut().find(|p| p.number == answer.id) else {
                continue;
            };
            pig.walk = answer.path.as_ref().map(Walk::new);
            if pig.walk.is_none() {
                let _ = ctx.tell(pig.owner, "The pig finds no way home.");
            }
        }
    }
}
