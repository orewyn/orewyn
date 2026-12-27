//! A worm: a mob of your own. It looks like a silverfish. It walks to the nearest player
//! within 16 blocks, around walls and lava, wanders when there is none, and goes away when
//! no player is within 128 blocks. `/worm <x> <y> <z>` makes one, and more come by
//! themselves in the dark, as `[plugin.spawns.silverfish]` of `orewyn.toml` says.
//!
//! ponytail: the worms are kept in memory, so after a reload they stand still. Upgrade path:
//! keep their numbers in `#[orewyn::save]` (the reload guide).
#![no_std]
#![forbid(unsafe_code)]

mod worm;

use orewyn::mobs::Walk;
use orewyn::paths::{PathAnswer, PathMode, PathQuery};
use orewyn::prelude::*;
use orewyn::sensors::{SenseAnswer, SenseQuery};
use worm::{CHASE, DESPAWN, HEIGHT, LOOKS, THINK, WIDTH, Worm};

/// The worms of one world.
#[orewyn::plugin]
#[derive(Default)]
struct Worms {
    world: Option<WorldHandle>,
    worms: Vec<Worm>,
    made: u32,
}

fn warn<T>(ctx: &mut Ctx, result: Result<T, Error>) {
    if let Err(e) = result {
        ctx.warn(e.message());
    }
}

#[orewyn::handlers]
impl Worms {
    #[orewyn::command("worm <x:int> <y:int> <z:int>")]
    fn worm(&mut self, ctx: &mut Ctx, cmd: &Command, x: i32, y: i32, z: i32) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let at = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
        let number = self.made + 1;
        ctx.spawn_entity(world, number, LOOKS, at, [0.0; 2])?;
        self.made = number;
        self.world = Some(world);
        self.worms.push(Worm::new(number, cmd.sender));
        Ok(())
    }

    /// The spawn cycle made a worm: run it like the others.
    #[orewyn::on_world("orewyn:world/entity-spawned")]
    fn spawned(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let (Some(entity), Ok(world)) = (&event.entity, ctx.world(&event.world)) else {
            return;
        };
        let known = self.worms.iter().any(|w| w.number == entity.number);
        // Only an entity of this plugin can be read.
        let ours = matches!(ctx.entity(world, entity.number), Ok(Some(_)));
        if ours && !known {
            self.world = Some(world);
            self.worms.push(Worm::new(entity.number, None));
        }
    }

    /// A worm despawned.
    #[orewyn::on_world("orewyn:world/entity-removed")]
    fn removed(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let (Some(entity), Ok(world)) = (&event.entity, ctx.world(&event.world)) else {
            return;
        };
        if matches!(ctx.entity(world, entity.number), Ok(None)) {
            self.worms.retain(|w| w.number != entity.number);
        }
    }

    /// Every worm in one tick, and one call of each kind for all of them.
    #[orewyn::tick]
    fn crawl(&mut self, ctx: &mut Ctx) {
        let Some(world) = self.world else {
            return;
        };
        let now = ctx.tick();
        let age = u32::try_from(now).unwrap_or(u32::MAX);
        let (mut drives, mut senses, mut paths) = (Vec::new(), Vec::new(), Vec::new());
        for worm in &mut self.worms {
            // Not there yet in the tick that spawned it.
            let Ok(Some(state)) = ctx.entity(world, worm.number) else {
                continue;
            };
            worm.mind.at = state.position.into();
            drives.push(worm.live(age, state.rotation.yaw));
            // Spread over the ticks, so they do not all think at once.
            if !(now + u64::from(worm.number)).is_multiple_of(THINK) {
                continue;
            }
            let mut sense = SenseQuery::new(worm.number, worm.number);
            sense.follow_range = DESPAWN;
            senses.push(sense);
            if let Some(target) = worm.mind.wants {
                let id = worm.number;
                let mut path = PathQuery::new(
                    id,
                    PathMode::Walk,
                    state.position.into(),
                    WIDTH,
                    HEIGHT,
                    target,
                );
                path.follow_range = 32.0;
                paths.push(path);
            }
        }
        if !drives.is_empty() {
            let sent = ctx.drive_mobs(world, &drives);
            warn(ctx, sent);
        }
        if !senses.is_empty() {
            let asked = ctx.sense(world, &senses);
            warn(ctx, asked);
        }
        if !paths.is_empty() {
            let asked = ctx.find_paths(world, &paths);
            warn(ctx, asked);
        }
    }

    #[orewyn::sensed]
    fn sensed(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<SenseAnswer>>) {
        let Some(world) = self.world else {
            return;
        };
        for answer in reply.result.iter().flatten() {
            let Some(index) = self.worms.iter().position(|w| w.number == answer.id) else {
                continue;
            };
            let Some(senses) = &answer.senses else {
                continue;
            };
            let worm = &mut self.worms[index];
            let Some(nearest) = senses.players.first() else {
                // The spawn cycle despawns its own worms.
                let Some(owner) = worm.owner else {
                    worm.mind.player = None;
                    continue;
                };
                let removed = ctx.remove_entity(world, worm.number);
                warn(ctx, removed);
                // The owner may have left.
                let _ = ctx.tell(owner, "The worm burrows away.");
                self.worms.remove(index);
                continue;
            };
            let [x, y, z] = worm.mind.at;
            let [px, py, pz] = nearest.position;
            let far = (px - x) * (px - x) + (py - y) * (py - y) + (pz - z) * (pz - z);
            let smelt = (far <= CHASE * CHASE).then_some(nearest.position);
            if let (Some(owner), Some(_), None) = (worm.owner, smelt, worm.mind.player) {
                let _ = ctx.tell(owner, "The worm smells a player.");
            }
            worm.mind.player = smelt;
        }
    }

    #[orewyn::pathed]
    fn pathed(&mut self, _ctx: &mut Ctx, reply: &Answer<Vec<PathAnswer>>) {
        for answer in reply.result.iter().flatten() {
            if let Some(worm) = self.worms.iter_mut().find(|w| w.number == answer.id) {
                worm.walk = answer.path.as_ref().map(Walk::new);
            }
        }
    }
}
