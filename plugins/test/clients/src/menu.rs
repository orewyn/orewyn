//! The test plugins of `host:menus` and of operator levels.

use orewyn::prelude::*;

use crate::joined;

/// Says the operator level of each player who joins.
#[orewyn::plugin(id = "test:operator")]
pub struct Operator;

#[orewyn::handlers(id = "test:operator")]
impl Operator {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event)
            && let Ok(level) = ctx.operator_level(event.player)
        {
            let _ = ctx.tell(event.player, &format!("operator level {level}"));
        }
    }
}

fn shop(bread: u8) -> Menu {
    let item = MenuItem::new("bread")
        .count(bread)
        .name(text!("Bread").color("gold"))
        .lore(Text::plain("Fresh"));
    Menu::new(2, text!("Shop"))
        .item(4, item)
        .item(9, MenuItem::new("minecraft:stone"))
}

/// Opens a menu for each player who joins, changes it 5 ticks later, closes
/// it 10 ticks later, and says what the host refuses.
#[orewyn::plugin(id = "test:menu")]
#[derive(Default)]
pub struct Shop {
    shown: Vec<(PlayerHandle, u64)>,
}

#[orewyn::handlers(id = "test:menu")]
impl Shop {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) {
            return;
        }
        let bad = Menu::new(1, text!("x")).item(0, MenuItem::new("no_such_item"));
        if let Err(e) = ctx.open_menu(event.player, 2, &bad) {
            let _ = ctx.tell(event.player, &format!("{e}"));
        }
        if ctx.open_menu(event.player, 1, &shop(1)).is_ok() {
            self.shown.push((event.player, ctx.tick()));
        }
    }

    #[orewyn::react("orewyn:player/menu-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuClick>) {
        let c = &r.event;
        if c.plugin == "test:menu" {
            let text = format!("click {} {} {} {}", c.menu, c.slot, c.button, c.shift);
            let _ = ctx.tell(c.player, &text);
        }
    }

    #[orewyn::react("orewyn:player/menu-closed")]
    fn closed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuClosed>) {
        let c = &r.event;
        let _ = ctx.tell(c.player, &format!("closed {}", c.menu));
        // The player closed it: stop changing it.
        self.shown.retain(|(p, _)| *p != c.player);
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        let now = ctx.tick();
        let shown = core::mem::take(&mut self.shown);
        for (p, at) in shown {
            if now == at + 5 {
                let _ = ctx.open_menu(p, 1, &shop(2));
            }
            if now >= at + 10 {
                let _ = ctx.close_menu(p, 1);
            } else {
                self.shown.push((p, at));
            }
        }
    }
}
