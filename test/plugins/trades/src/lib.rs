//! The test plugin of the trade screen of `host:menus`. It spawns a trader by each player
//! who joins and opens its screen on a use. It sells an emerald for 4 wheat twice. After a
//! trade it states the offers again with one more, and after a trade of bread it takes the
//! trader away.
//!
//! A use of a villager that it did not spawn opens a screen that sells an emerald for 4
//! wheat. The uses, the experience and the level are in the villager's saved data.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::data::EntityName;
use orewyn::nbt_data::{DataTarget, Tag};
use orewyn::prelude::*;
use orewyn::{Answer, Ticket};

/// The number of the villager that the plugin spawns.
const TRADER: u32 = 1;
/// The number of its menu.
const STALL: u32 = 1;
/// The number of the menu on a villager of the world.
const VILLAGE: u32 = 2;

#[orewyn::plugin(id = "test:trades")]
#[derive(Default)]
struct Trades {
    sold: u32,
    more: bool,
    /// The world of the trader.
    world: String,
    /// The villager of the world whose data was asked for, and for whom.
    asked: Option<(Ticket, PlayerHandle, u128)>,
    /// The villager that the last such screen is on, with its uses.
    village: Option<(u128, i32)>,
}

/// The number at `key` of a compound, or 0.
fn int(of: &Tag, key: &str) -> i32 {
    match of {
        Tag::Compound(map) => match map.get(key) {
            Some(Tag::Int(n)) => *n,
            _ => 0,
        },
        _ => 0,
    }
}

/// The offer that the villager's saved data holds first.
fn first_offer(data: &Tag) -> Option<&Tag> {
    let Tag::Compound(entity) = data else {
        return None;
    };
    let Tag::Compound(offers) = entity.get("Offers")? else {
        return None;
    };
    match offers.get("Recipes")? {
        Tag::List(recipes) => recipes.first(),
        _ => None,
    }
}

impl Trades {
    fn menu(&self) -> TradeMenu {
        let item = MenuItem::new;
        let emerald = Trade::new(item("wheat").count(4), item("emerald"));
        let bread = Trade::new(item("emerald"), item("bread"));
        let menu = TradeMenu::new(text!("Stall"))
            .level(1, self.sold)
            .trade(emerald.uses(self.sold, 2).xp(1))
            .trade(bread.uses(0, 10));
        if self.more {
            menu.trade(Trade::new(item("stone"), item("dirt")))
        } else {
            menu
        }
    }
}

#[orewyn::handlers(id = "test:trades")]
impl Trades {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if event.other_world.is_empty()
            && let Ok(world) = ctx.world(&event.world)
        {
            self.world.clone_from(&event.world);
            let at = [2.5, 63.0, 0.5];
            let _ = ctx.spawn_mob(world, TRADER, "villager", at, [0.0, 0.0], 20.0, None);
        }
    }

    #[orewyn::react("orewyn:player/interact-entity")]
    fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerInteractEntity>) {
        let HitTarget::Entity(e) = &r.event.target else {
            return;
        };
        if e.plugin == "test:trades" && e.number == TRADER {
            let _ = ctx.open_trades(r.event.player, STALL, TRADER, &self.menu());
        } else if e.plugin.is_empty() && e.kind == "villager" && r.event.hand == Hand::Main {
            let uuid = format!("{:032x}", e.uuid);
            if let Ok(ticket) = ctx.fetch_data(DataTarget::Entity(&uuid), "") {
                self.asked = Some((ticket, r.event.player, e.uuid));
            }
        }
    }

    #[orewyn::data_read]
    fn read(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<Tag>>) {
        let Some((_, player, uuid)) = self.asked.take_if(|(t, ..)| *t == reply.ticket) else {
            return;
        };
        let Some(data) = reply.result.as_ref().ok().and_then(|d| d.first()) else {
            return;
        };
        let uses = first_offer(data).map_or(0, |o| int(o, "uses"));
        let level = match data {
            Tag::Compound(entity) => entity.get("VillagerData").map_or(0, |v| int(v, "level")),
            _ => 0,
        };
        self.village = Some((uuid, uses));
        let emerald = Trade::new(MenuItem::new("wheat").count(4), MenuItem::new("emerald"))
            .uses(u32::try_from(uses).unwrap_or(0), 10);
        let menu = TradeMenu::new(text!("Village"))
            .level(
                u8::try_from(level).unwrap_or(1),
                u32::try_from(int(data, "Xp")).unwrap_or(0),
            )
            .trade(emerald);
        let _ = ctx.open_trades(player, VILLAGE, EntityName::Uuid(uuid), &menu);
    }

    /// Writes what a trade left into the villager's saved data.
    fn keep(&mut self, ctx: &mut Ctx, times: u16) {
        let Some((uuid, uses)) = self.village.as_mut() else {
            return;
        };
        *uses += i32::from(times);
        let saved = format!(
            "{{Xp:{uses},VillagerData:{{level:2}},Offers:{{Recipes:[{{buy:{{id:\"minecraft:wheat\",count:4}},sell:{{id:\"minecraft:emerald\",count:1}},uses:{uses},maxUses:10}}]}}}}"
        );
        let uuid = format!("{uuid:032x}");
        let _ = ctx.merge_data(DataTarget::Entity(&uuid), "", &saved);
    }

    #[orewyn::react("orewyn:player/menu-trade")]
    fn traded(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuTrade>) {
        let t = &r.event;
        let _ = ctx.tell(
            t.player,
            &format!("trade {} {} {}", t.menu, t.offer, t.times),
        );
        if t.menu == VILLAGE {
            self.keep(ctx, t.times);
        } else if t.offer == 0 {
            self.sold += u32::from(t.times);
            self.more = true;
            let _ = ctx.open_trades(t.player, STALL, TRADER, &self.menu());
        } else if let Ok(world) = ctx.world(&self.world) {
            let _ = ctx.remove_entity(world, TRADER);
        }
    }

    #[orewyn::react("orewyn:player/menu-closed")]
    fn closed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuClosed>) {
        let _ = ctx.tell(r.event.player, &format!("closed {}", r.event.menu));
    }
}
