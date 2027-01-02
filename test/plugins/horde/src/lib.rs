//! The test plugin of many mobs: `horde spawn`, `horde read` and `horde trap`.
#![no_std]

use orewyn::prelude::*;

mod stand;

/// Spawns zombies and reads them all; its manifest has the spawn rules of the tests.
#[orewyn::plugin(id = "test:horde")]
#[derive(Default)]
pub struct Horde {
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

    /// Traps, for the test that turns the plugin off after it did.
    #[orewyn::command("horde trap")]
    fn trap(&mut self, _ctx: &mut Ctx, _cmd: &Command) {
        panic!("a trap on command")
    }

    /// Keeps `count` armour stands, `movers` of which move each tick, for the benchmark `load`.
    #[orewyn::command("horde stand <world:word> <count:int(0..20000)> <movers:int(0..20000)>")]
    fn stand(&mut self, _ctx: &mut Ctx, _cmd: &Command, world: &str, count: i64, movers: i64) {
        self.stand.ask(world, count, movers);
    }

    #[orewyn::tick]
    fn stands(&mut self, ctx: &mut Ctx) {
        self.stand.tick(ctx);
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
        let first = mobs
            .first()
            .map(|m| (m.number, <[f64; 3]>::from(m.position), &m.components));
        ctx.tell(
            player,
            &format!("read {zombies} {healthy} {grounded} {first:?}"),
        )
    }
}
