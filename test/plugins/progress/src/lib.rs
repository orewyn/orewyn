//! `test:progress` acts on the hotbar slot that a player picks: 1 grants two advancements, 2
//! reads and revokes one, 3 changes and reads a statistic, and at first the counters of time, 4 shows a toast, 5 uses an eye
//! of ender that flies far, 6 one that flies near, 8 gives a recipe, 0 takes every recipe, and
//! any other asks for what does not exist. A use of an entity tells of a trade with it: of a
//! bread with the main hand, and of two emeralds with the other. A use of a saddled mob with
//! shears takes the saddle off and tells of that instead. A use of a mob with some items
//! tells of an item that passed between the player and the mob (`handover`).
#![no_std]
extern crate alloc;

mod handover;

use alloc::format;
use alloc::vec::Vec;

use orewyn::Uuid;
use orewyn::events::{
    AdvancementDone, AdvancementLoad, AdvancementRevoke, HitTarget, PlayerHeldSlot,
    PlayerInteractEntity, Reaction, StatisticChange,
};
use orewyn::prelude::*;

/// Its message goes out.
const HEARD: &str = "minecraft:story/mine_stone";
/// Its message is stopped.
const QUIET: &str = "minecraft:story/upgrade_tools";
const BELLS: &str = "minecraft:bell_ring";
/// The counters of time, whose changes no plugin is told of.
const TIMES: [&str; 5] = [
    "minecraft:play_time",
    "minecraft:total_world_time",
    "minecraft:time_since_death",
    "minecraft:time_since_rest",
    "minecraft:sneak_time",
];
/// Earned by an eye of ender that flies at least 100 blocks on the ground.
const EYE: &str = "test:eye";
const EYE_JSON: &str = r#"{"criteria":{"far":{"trigger":"minecraft:used_ender_eye",
    "conditions":{"distance":{"min":100}}}}}"#;

/// Earned by a trade with a villager that gives at least 2 emeralds.
const TRADE: &str = "test:trade";
const TRADE_JSON: &str = r#"{"criteria":{"paid":{"trigger":"minecraft:villager_trade",
    "conditions":{"villager":{"type":"minecraft:entity_properties","entity":"this",
        "predicate":{"minecraft:entity_type":"minecraft:villager"}},
    "item":{"items":"minecraft:emerald","count":{"min":2}}}}}}"#;

/// Earned by shearing the saddle off a horse.
const SHEAR: &str = "test:shear";
const SHEAR_JSON: &str = r#"{"criteria":{"off":{"trigger":"minecraft:player_sheared_equipment",
    "conditions":{"entity":{"type":"minecraft:entity_properties","entity":"this",
        "predicate":{"minecraft:entity_type":"minecraft:horse"}},
    "item":{"items":"minecraft:saddle"}}}}}"#;

/// A saddle to take off a mob, and for whom.
struct Shorn {
    player: PlayerHandle,
    mob: Uuid,
    saddle: Item,
}

/// The saddle to take off the used mob, if the player holds shears.
fn shearable(ctx: &Ctx, used: &PlayerInteractEntity) -> Result<Option<Shorn>, Error> {
    let HitTarget::Entity(entity) = &used.target else {
        return Ok(None);
    };
    let held = 36 + ctx.held_slot(used.player)?;
    let shears = ctx.inventory(used.player)?;
    let shears = shears
        .iter()
        .any(|(at, i)| *at == held && i.id() == "minecraft:shears");
    if !shears {
        return Ok(None);
    }
    let world = ctx.world_of(used.player)?;
    let near = ctx.mobs_near(world, entity.position, 0.5)?;
    let mob = near.iter().find(|m| m.uuid == entity.uuid);
    let saddle = mob.and_then(|m| m.worn(EquipmentSlot::Saddle));
    Ok(saddle.map(|saddle| Shorn {
        player: used.player,
        mob: entity.uuid,
        saddle: saddle.clone(),
    }))
}

/// A decision changes nothing, so this runs in the tick after it.
fn shear(ctx: &mut Ctx, shorn: &Shorn) -> Result<(), Error> {
    ctx.equip_any(shorn.mob, &[(EquipmentSlot::Saddle, None)])?;
    ctx.raise_player_sheared_equipment(shorn.player, shorn.mob, &shorn.saddle)
}

fn trade(ctx: &mut Ctx, used: PlayerInteractEntity) -> Result<(), Error> {
    let HitTarget::Entity(entity) = used.target else {
        return Ok(());
    };
    let got = match used.hand {
        Hand::Main => Item::new("minecraft:bread"),
        Hand::Off => Item::new("minecraft:emerald").count(2),
    };
    ctx.raise_villager_trade(used.player, entity.uuid, &got)
}

fn act(ctx: &mut Ctx, player: PlayerHandle, slot: u8) -> Result<(), Error> {
    match slot {
        1 => {
            ctx.grant_advancement(player, HEARD)?;
            ctx.grant_advancement(player, QUIET)
        }
        2 => {
            let done = ctx.advancement(player, HEARD)?.done;
            ctx.tell(player, &format!("done before: {done}"))?;
            ctx.revoke_advancement(player, HEARD)
        }
        3 => {
            let before = ctx.statistic(player, StatKind::Custom, BELLS)?;
            ctx.tell(player, &format!("bells: {before}"))?;
            if before == 0 {
                // Before the bells: once their change is told, so would these be.
                for key in TIMES {
                    ctx.add_statistic(player, StatKind::Custom, key, 1)?;
                }
                ctx.add_statistic(player, StatKind::Custom, BELLS, 3)
            } else {
                ctx.set_statistic(player, StatKind::Custom, BELLS, 10)
            }
        }
        4 => ctx.show_toast(player, "minecraft:diamond", "A toast", Frame::Goal),
        8 => ctx.give_recipe(player, "chest"),
        0 => ctx.take_recipe(player, "*"),
        // Spawn is at 0.5, 0.5: the near one is far only if its height counted.
        5 => ctx.raise_used_ender_eye(player, BlockPos::new(300, 0, 0)),
        6 => ctx.raise_used_ender_eye(player, BlockPos::new(50, 1000, 0)),
        _ => {
            let wrong: [Result<(), Error>; 5] = [
                ctx.grant_advancement(player, "test:nowhere"),
                ctx.grant_criterion(player, HEARD, "nothing"),
                ctx.add_statistic(player, StatKind::Custom, "test:made_up", 1),
                ctx.show_toast(player, "minecraft:no_such_item", "no", Frame::Task),
                ctx.give_recipe(player, "test:no_recipe"),
            ];
            for why in wrong.into_iter().filter_map(Result::err) {
                ctx.tell(player, why.message())?;
            }
            let done = ctx.advancement(player, HEARD)?.done;
            ctx.tell(player, &format!("done after: {done}"))
        }
    }
}

#[orewyn::plugin(id = "test:progress")]
#[derive(Default)]
struct Progress {
    shorn: Vec<Shorn>,
}

#[orewyn::handlers(id = "test:progress")]
impl Progress {
    #[orewyn::react("orewyn:advancement/load")]
    fn load(&mut self, ctx: &mut Ctx, _event: &Reaction<'_, AdvancementLoad>) {
        let own = [(EYE, EYE_JSON), (TRADE, TRADE_JSON), (SHEAR, SHEAR_JSON)];
        for (name, json) in own.into_iter().chain(handover::ADVANCEMENTS) {
            if let Err(e) = ctx.add_advancement(name, json) {
                ctx.warn(e.message());
            }
        }
    }

    #[orewyn::react("orewyn:player/held-slot")]
    fn picked(&mut self, ctx: &mut Ctx, event: &Reaction<'_, PlayerHeldSlot>) {
        let picked = event.event;
        if let Err(e) = act(ctx, picked.player, picked.slot) {
            ctx.warn(e.message());
        }
    }

    #[orewyn::react("orewyn:player/interact-entity")]
    fn used(&mut self, ctx: &mut Ctx, event: &Reaction<'_, PlayerInteractEntity>) {
        let used = event.event.clone();
        if let Err(e) = handover::tell(ctx, &used).and_then(|()| trade(ctx, used)) {
            ctx.warn(e.message());
        }
    }

    #[orewyn::on("orewyn:player/interact-entity")]
    fn sheared(
        &mut self,
        ctx: &mut Ctx,
        event: &PlayerInteractEntity,
    ) -> Decisions<PlayerInteractEntity> {
        match shearable(ctx, event) {
            Ok(Some(shorn)) => {
                self.shorn.push(shorn);
                Decisions::new().cancel()
            }
            Ok(None) => Decisions::new(),
            Err(e) => {
                ctx.warn(e.message());
                Decisions::new()
            }
        }
    }

    #[orewyn::tick]
    fn shear_off(&mut self, ctx: &mut Ctx) {
        for shorn in core::mem::take(&mut self.shorn) {
            if let Err(e) = shear(ctx, &shorn) {
                ctx.warn(e.message());
            }
        }
    }

    #[orewyn::on("orewyn:advancement/done")]
    fn done(&mut self, _ctx: &mut Ctx, event: &AdvancementDone) -> Decisions<AdvancementDone> {
        if event.advancement == QUIET {
            Decisions::new().cancel()
        } else {
            Decisions::new()
        }
    }

    #[orewyn::react("orewyn:advancement/done")]
    fn heard(&mut self, ctx: &mut Ctx, event: &Reaction<'_, AdvancementDone>) {
        let line = format!("done: {}", event.event.advancement);
        // A player that left again has a stale handle: nobody is there to tell.
        let _ = ctx.tell(event.event.player, &line);
    }

    #[orewyn::react("orewyn:advancement/revoke")]
    fn revoked(&mut self, ctx: &mut Ctx, event: &Reaction<'_, AdvancementRevoke>) {
        let line = format!("revoked: {}", event.event.advancement);
        let _ = ctx.tell(event.event.player, &line);
    }

    #[orewyn::react("orewyn:statistic/change")]
    fn counted(&mut self, ctx: &mut Ctx, event: &Reaction<'_, StatisticChange>) {
        let change = event.event;
        if change.key == BELLS {
            let line = format!("changed: {} by {}", change.value, change.amount);
            let _ = ctx.tell(change.player, &line);
        } else if TIMES.contains(&change.key.as_str()) {
            let line = format!("time told: {}", change.key);
            let _ = ctx.tell(change.player, &line);
        }
    }
}
