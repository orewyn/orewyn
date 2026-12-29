//! The test plugin of `orewyn:world/entity-damage` and `entity-death`: cows are hurt by one
//! point, pigs not at all, chickens leave a diamond more, and sheep do not die. A villager
//! that a zombie kills turns into a zombie villager. `/bite` has one mob hurt another to death.
#![no_std]

extern crate alloc;

mod turn;

use alloc::format;
use alloc::vec::Vec;

use orewyn::cmd::Entity;
use orewyn::nbt_data::{DataTarget, Tag};
use orewyn::prelude::*;
use orewyn::{Answer, Ticket};

#[orewyn::plugin(id = "test:mob-events")]
#[derive(Default)]
struct MobEvents {
    turning: Vec<turn::Turning>,
    /// The read that `/looks` asked for.
    shown: Option<Ticket>,
}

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
        if let Some(mob) = &e.killer_mob {
            let charged = if e.killer_charged { " charged" } else { "" };
            let by = format!("{} {:032x}{charged}", mob.kind, mob.uuid.0);
            ctx.info(format!("slain {kind} by {by}"));
        }
        if turn::turns(e) {
            self.keep(&e.entity);
            return Decisions::new().cancel();
        }
        if e.entity.kind == "sheep" {
            return Decisions::new().cancel();
        }
        Decisions::new()
            .add_drop(BlockDrop::new("minecraft:diamond", 1))
            .set_experience(7)
    }

    #[orewyn::command("bite <victim:entities> <by:entities>")]
    fn bite(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        victim: &[Entity],
        by: &[Entity],
    ) -> Result<(), Error> {
        let (Some(victim), Some(by)) = (victim.first(), by.first()) else {
            return Err(Error::new("nobody"));
        };
        // The mobs of the tests give no villager a health, so it gets one here.
        ctx.set_attribute_any(victim.uuid, "max_health", 20.0)?;
        ctx.damage_any_by(victim.uuid, "mob_attack", 100.0, by.uuid, None)
    }

    #[orewyn::command("looks <who:entities>")]
    fn looks(&mut self, ctx: &mut Ctx, _cmd: &Command, who: &[Entity]) -> Result<(), Error> {
        let first = who.first().ok_or_else(|| Error::new("nobody"))?;
        let target = DataTarget::Entity(first.uuid);
        self.shown = Some(ctx.fetch_data(target, "VillagerData")?);
        Ok(())
    }

    #[orewyn::tick]
    fn tick(&mut self, ctx: &mut Ctx) {
        if let Err(why) = self.read(ctx) {
            ctx.info(format!("no turn: {why}"));
        }
    }

    #[orewyn::data_read]
    fn data_read(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<Tag>>) -> Result<(), Error> {
        if self.shown == Some(reply.ticket) {
            ctx.info(format!("looks {:?}", reply.result));
            return Ok(());
        }
        self.turn(ctx, reply)
    }
}
