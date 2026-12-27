//! The test plugin of the trade screen of `host:menus`. It spawns a trader by each player
//! who joins and opens its screen on a use. It sells an emerald for 4 wheat twice. After a
//! trade it states the offers again with one more, and after a trade of bread it takes the
//! trader away.
#![no_std]

extern crate alloc;

use alloc::string::String;

use orewyn::prelude::*;

/// The number of the villager that the plugin spawns.
const TRADER: u32 = 1;
/// The number of its menu.
const STALL: u32 = 1;

#[orewyn::plugin(id = "test:trades")]
#[derive(Default)]
struct Trades {
    sold: u32,
    more: bool,
    /// The world of the trader.
    world: String,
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
        let mine = matches!(
            &r.event.target,
            HitTarget::Entity(e) if e.plugin == "test:trades" && e.number == TRADER
        );
        if mine {
            let _ = ctx.open_trades(r.event.player, STALL, TRADER, &self.menu());
        }
    }

    #[orewyn::react("orewyn:player/menu-trade")]
    fn traded(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuTrade>) {
        let t = &r.event;
        let _ = ctx.tell(
            t.player,
            &format!("trade {} {} {}", t.menu, t.offer, t.times),
        );
        if t.offer == 0 {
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
