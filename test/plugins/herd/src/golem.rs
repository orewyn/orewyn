//! The copper golem of `test:herd`. While a player holds a diamond, an empty-handed one gets
//! three in its hand, which it keeps. While a player holds a feather it shows that it has
//! weathered and drops an item. A player with a stick kills it.

use orewyn::chunks::db::decode;
use orewyn::chunks::mobs::{MobAction, MobBatch, MobLooks, MobMind, MobSenses, MobWorld};
use orewyn::items::EquipmentSlot;
use orewyn::items::Item;
use orewyn::prelude::Ctx;

#[derive(Debug)]
pub struct Golem;

impl MobMind for Golem {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let feather = Some("minecraft:feather");
        let mut looks = MobLooks::default();
        if senses
            .players
            .iter()
            .any(|p| p.held[0].as_deref() == feather)
        {
            looks = looks
                .name("weather_state", "weathered")
                .name("state", "dropping_item");
        }
        MobAction {
            looks,
            keep: senses.held.is_some(),
            ..MobAction::facing(senses.yaw)
        }
    }
}

/// What the plugin does to its golems besides their minds: only it can put an item in a
/// mob's hand.
pub fn hands(ctx: &mut Ctx, mobs: &[u8]) -> Result<(), orewyn::prelude::Error> {
    let Some(batch) = decode::<MobBatch>(mobs) else {
        return Ok(());
    };
    let shows = |item| {
        let item = Some(item);
        batch.players.iter().any(|p| p.held[0].as_deref() == item)
    };
    for golem in batch.mobs.iter().filter(|m| m.kind == "copper_golem") {
        let uuid = orewyn::Uuid(golem.id);
        if golem.held.is_none() && shows("minecraft:diamond") {
            let stack = Item::new("diamond").count(3);
            ctx.equip_any(uuid, &[(EquipmentSlot::MainHand, Some(stack))])?;
        } else if golem.held.is_some() && shows("minecraft:stick") {
            ctx.kill_any(uuid)?;
        }
    }
    Ok(())
}
