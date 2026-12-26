//! The test plugin of the bodies of plugin mobs. It only spawns them and hears of them: cow 1
//! is strong, cow 2 lets nobody lead it, cow 3 dies of one blow and cow 4 lets nobody use it.
//! A skeleton wears what a dispenser puts on it.
#![no_std]

use orewyn::prelude::*;

/// The number of the cow that lets nobody lead it.
const STUBBORN: u32 = 2;
/// The number of the cow that lets nobody use it, so nobody rides it.
const SHY: u32 = 4;

#[orewyn::plugin(id = "test:mob-body")]
#[derive(Default)]
struct MobBody;

fn cow(ctx: &mut Ctx, number: u32, x: f64, health: f32) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    let loot = Some("minecraft:entities/cow");
    ctx.spawn_mob(
        world,
        number,
        "cow",
        [x, 63.0, 0.5],
        [0.0, 0.0],
        health,
        loot,
    )
}

fn shy(target: &HitTarget) -> bool {
    matches!(target, HitTarget::Entity(e) if e.number == SHY)
}

#[orewyn::handlers(id = "test:mob-body")]
impl MobBody {
    #[orewyn::command("herd strong")]
    fn strong(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        cow(ctx, 1, 2.5, 100.0)
    }

    #[orewyn::command("herd stubborn")]
    fn stubborn(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        cow(ctx, STUBBORN, -1.5, 100.0)
    }

    #[orewyn::command("herd shy")]
    fn shy(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        cow(ctx, SHY, -1.0, 100.0)
    }

    #[orewyn::command("herd guard")]
    fn guard(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let at = [2.5, 63.0, 3.5];
        ctx.spawn_mob(world, 5, "skeleton", at, [0.0, 0.0], 20.0, None)
    }

    #[orewyn::command("herd weak")]
    fn weak(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        cow(ctx, 3, 2.5, 2.0)
    }

    #[orewyn::on("orewyn:world/entity-damage")]
    fn damage(&mut self, ctx: &mut Ctx, e: &EntityDamage) -> Decisions<EntityDamage> {
        let (number, kind) = (e.entity.number, &e.kind);
        ctx.info(format!("blow {number} {kind}"));
        if kind == "minecraft:player_attack" {
            return Decisions::new().set_damage(3.0);
        }
        Decisions::new()
    }

    #[orewyn::on("orewyn:world/entity-death")]
    fn death(&mut self, ctx: &mut Ctx, e: &EntityDeath) -> Decisions<EntityDeath> {
        let drops: Vec<&str> = e.drops.iter().map(|d| d.item.as_str()).collect();
        let number = e.entity.number;
        ctx.info(format!("death {number} {}", drops.join(",")));
        Decisions::new().add_drop(BlockDrop::new("minecraft:diamond", 1))
    }

    #[orewyn::on("orewyn:player/leash-entity")]
    fn leash(&mut self, ctx: &mut Ctx, e: &PlayerLeashEntity) -> Decisions<PlayerLeashEntity> {
        ctx.info(format!("leash {}", e.target.number));
        if e.target.number == STUBBORN {
            return Decisions::new().cancel();
        }
        Decisions::new()
    }

    #[orewyn::on("orewyn:player/interact-entity")]
    fn used(
        &mut self,
        _ctx: &mut Ctx,
        e: &PlayerInteractEntity,
    ) -> Decisions<PlayerInteractEntity> {
        if shy(&e.target) {
            return Decisions::new().cancel();
        }
        Decisions::new()
    }

    #[orewyn::react("orewyn:player/mount")]
    fn mount(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMount>) {
        ctx.info(format!("mounted {}", r.event.vehicle.kind));
    }
}
