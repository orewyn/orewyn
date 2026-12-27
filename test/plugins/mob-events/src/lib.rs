//! The test plugin of `orewyn:world/entity-damage` and `entity-death`: cows are hurt by one
//! point, pigs not at all, chickens leave a diamond more, and sheep do not die.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:mob-events")]
#[derive(Default)]
struct MobEvents;

#[orewyn::handlers(id = "test:mob-events")]
impl MobEvents {
    #[orewyn::on("orewyn:world/entity-damage")]
    fn damage(&mut self, ctx: &mut Ctx, e: &EntityDamage) -> Decisions<EntityDamage> {
        let by = e.attacker.is_some();
        ctx.info(format!(
            "hit {} {} {} {by}",
            e.entity.kind, e.kind, e.damage
        ));
        match e.entity.kind.as_str() {
            "pig" => Decisions::new().cancel(),
            "cow" => Decisions::new().set_damage(1.0),
            _ => Decisions::new(),
        }
    }

    #[orewyn::on("orewyn:world/entity-death")]
    fn death(&mut self, ctx: &mut Ctx, e: &EntityDeath) -> Decisions<EntityDeath> {
        let drops: Vec<&str> = e.drops.iter().map(|d| d.item.as_str()).collect();
        let (kind, by) = (&e.entity.kind, e.killer.is_some());
        ctx.info(format!("death {kind} {} {by}", drops.join(",")));
        if e.entity.kind == "sheep" {
            return Decisions::new().cancel();
        }
        Decisions::new()
            .add_drop(BlockDrop::new("minecraft:diamond", 1))
            .set_experience(7)
    }
}
