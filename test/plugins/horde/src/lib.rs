//! The test plugin of many mobs: `horde spawn` and `horde read`, and the cows of the
//! benchmark `world:pen-plugin`.
#![no_std]

use orewyn::mobs::{Drive, MobDrive};
use orewyn::prelude::*;

mod stand;

/// Spawns zombies and reads them all; its manifest has the spawn rules of the tests.
#[orewyn::plugin(id = "test:horde")]
#[derive(Default)]
pub struct Horde {
    /// Whether it runs its cows: only the benchmark asks.
    herding: bool,
    /// The armour stands of the benchmark `load`: only it asks.
    stand: stand::Stand,
}

#[orewyn::handlers(id = "test:horde")]
impl Horde {
    /// Spawns `count` zombies in rows on the floor, and says how many, and why it stopped.
    #[orewyn::command("horde spawn <count:int(1..5000)>")]
    fn spawn(&mut self, ctx: &mut Ctx, cmd: &Command, count: i64) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world("orewyn:world")?;
        let count = u32::try_from(count).unwrap_or(0);
        let mut spawned = 0;
        let mut why = String::from("ok");
        for number in 0..count {
            let at = [
                f64::from(number % 40) * 0.5 - 9.75,
                63.0,
                f64::from(number / 40) * 0.5 + 2.5,
            ];
            if let Err(e) = ctx.spawn_entity(world, number, "zombie", at, [0.0, 0.0]) {
                why = String::from(e.message());
                break;
            }
            spawned += 1;
        }
        if spawned > 0 {
            ctx.attach_component(world, 0, "test:horde-mark", &[1, 2, 3, 4])?;
        }
        ctx.tell(player, &format!("spawned {spawned}: {why}"))
    }

    /// Spawns one cow of the benchmark's pen; from then on the plugin runs its cows.
    #[orewyn::command("horde cow <number:int(0..5000)> <x:int(0..31)> <z:int(0..200)>")]
    fn cow(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        number: i64,
        x: i64,
        z: i64,
    ) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let [number, x, z] = [number, x, z].map(|v| u32::try_from(v).unwrap_or(0));
        let at = [f64::from(x) + 0.5, 63.0, f64::from(z) + 0.5];
        self.herding = true;
        ctx.spawn_entity(world, number, "cow", at, [0.0, 0.0])
    }

    /// Keeps `count` armour stands, `movers` of which move each tick, for the benchmark `load`.
    #[orewyn::command("horde stand <world:word> <count:int(0..20000)> <movers:int(0..20000)>")]
    fn stand(&mut self, _ctx: &mut Ctx, _cmd: &Command, world: &str, count: i64, movers: i64) {
        self.stand.ask(world, count, movers);
    }

    /// The work of a plugin that runs many mobs: one read and one drive a tick. Each cow
    /// walks one quarter of the time, towards its own side.
    #[orewyn::tick]
    fn herd(&mut self, ctx: &mut Ctx) {
        self.stand.tick(ctx);
        if !self.herding {
            return;
        }
        let Ok(world) = ctx.world("orewyn:world") else {
            return;
        };
        let phase = ctx.tick() / 40;
        let drives: Vec<MobDrive> = ctx
            .entities(world)
            .unwrap_or_default()
            .into_iter()
            .map(|cow| {
                let walks = (u64::from(cow.number) + phase).is_multiple_of(4);
                let drive = if walks {
                    Drive {
                        ahead: 1.0,
                        speed: 0.2,
                        ..Drive::default()
                    }
                } else {
                    Drive::default()
                };
                // Four ways, by number.
                let yaw = f32::from(u8::try_from(cow.number % 4).unwrap_or(0)) * 90.0;
                MobDrive {
                    number: cow.number,
                    yaw,
                    drive,
                }
            })
            .collect();
        let _ = ctx.drive_mobs(world, &drives);
    }

    /// Reads every mob of the world in one call.
    #[orewyn::command("horde read")]
    fn read(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world("orewyn:world")?;
        let mobs = ctx.entities(world)?;
        let zombies = mobs.iter().filter(|m| m.kind == "zombie").count();
        let healthy = mobs.iter().filter(|m| m.health == Some(20.0)).count();
        let grounded = mobs.iter().filter(|m| m.on_ground).count();
        let first = mobs.first().map(|m| (m.number, <[f64; 3]>::from(m.position), &m.components));
        ctx.tell(
            player,
            &format!("read {zombies} {healthy} {grounded} {first:?}"),
        )
    }
}
