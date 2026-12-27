//! The test plugin of the trade screen of `host:menus`.

use orewyn::prelude::*;

use crate::joined;

/// The number of the villager that the plugin spawns.
const TRADER: u32 = 1;

/// Spawns a trader by each player who joins and opens its screen on a use. It sells an
/// emerald for 4 wheat twice. After a trade it states the offers again with one more, and
/// after a trade of bread it takes the trader away.
#[orewyn::plugin(id = "test:trades")]
#[derive(Default)]
pub struct Trades {
    sold: u32,
    bread: bool,
}

impl Trades {
    fn menu(&self) -> TradeMenu {
        let item = |id| MenuItem::new(id);
        let emerald = Trade::new(item("wheat").count(4), item("emerald"));
        let bread = Trade::new(item("emerald"), item("bread"));
        let menu = TradeMenu::new(text!("Stall"))
            .level(1, self.sold)
            .trade(emerald.uses(self.sold, 2).xp(1))
            .trade(bread.uses(0, 10));
        if self.bread {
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
        if joined(event)
            && let Ok(world) = ctx.world(&event.world)
        {
            let at = [2.5, 63.0, 0.5];
            let _ = ctx.spawn_mob(world, TRADER, "villager", at, [0.0, 0.0], 20.0, None);
        }
    }

    #[orewyn::react("orewyn:player/interact-entity")]
    fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerInteractEntity>) {
        let of_mine = matches!(
            &r.event.target,
            HitTarget::Entity(e) if e.plugin == "test:trades" && e.number == TRADER
        );
        if of_mine {
            let _ = ctx.open_trades(r.event.player, 1, TRADER, &self.menu());
        }
    }

    #[orewyn::react("orewyn:player/menu-trade")]
    fn traded(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuTrade>) {
        let t = &r.event;
        let text = format!("trade {} {} {}", t.menu, t.offer, t.times);
        let _ = ctx.tell(t.player, &text);
        if t.offer == 0 {
            self.sold += u32::from(t.times);
            self.bread = true;
            let _ = ctx.open_trades(t.player, 1, TRADER, &self.menu());
        } else if let Ok(world) = ctx.world("orewyn:world") {
            let _ = ctx.remove_entity(world, TRADER);
        }
    }

    #[orewyn::react("orewyn:player/menu-closed")]
    fn closed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuClosed>) {
        let _ = ctx.tell(r.event.player, &format!("closed {}", r.event.menu));
    }
}
