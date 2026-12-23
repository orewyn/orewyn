//! Resources, the shop menu and what each player sees of its purse.

use orewyn::prelude::*;

use crate::game::{Life, Match, Phase, stand};
use crate::map::{self, TEAMS};
use crate::rules::{Purse, Ware};

/// The number of the shop's menu.
const MENU: u32 = 1;
/// How near a forge or the spring a player collects.
const PICKUP: f64 = 3.0;

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= PICKUP)
}

fn menu(purse: Purse) -> Menu {
    Ware::ALL.iter().fold(
        Menu::new(
            3,
            text!("Shop: {} iron, {} crystals", purse.iron, purse.crystals),
        ),
        |menu, (slot, ware)| {
            let (item, name, (iron, crystals)) = ware.listing();
            let price = text!("{iron} iron, {crystals} crystals");
            menu.item(
                *slot,
                MenuItem::new(item).name(Text::plain(name)).lore(price),
            )
        },
    )
}

impl Match {
    pub fn open_shop(&self, ctx: &mut Ctx, player: PlayerHandle, at: [i32; 3]) -> bool {
        let shop = TEAMS.iter().any(|t| t.shop() == at);
        if let Some(f) = self.fighters.get(&player)
            && shop
            && self.phase == Phase::Playing
            && f.life == Life::Alive
        {
            let _ = ctx.open_menu(player, MENU, &menu(f.purse));
        }
        shop
    }

    pub fn shop_click(&mut self, ctx: &mut Ctx, click: &PlayerMenuClick) {
        let ware = Ware::ALL.iter().find(|(slot, _)| *slot == click.slot);
        let Some(f) = self.fighters.get_mut(&click.player) else {
            return;
        };
        if click.plugin != crate::GAME || click.menu != MENU || self.phase != Phase::Playing {
            return;
        }
        if ware.is_some_and(|(_, ware)| f.purse.buy(*ware)) {
            let _ = ctx.open_menu(click.player, MENU, &menu(f.purse));
        }
    }

    /// Once a second: iron at a player's own forge, a crystal each two seconds at the spring,
    /// and the sidebar.
    pub fn income(&mut self, ctx: &mut Ctx, second: u64) {
        let playing = self.phase == Phase::Playing;
        for (player, f) in &mut self.fighters {
            if playing && f.life == Life::Alive {
                if near(f.position, stand(TEAMS[f.team].forge())) {
                    f.purse.iron += 2;
                }
                if second.is_multiple_of(2) && near(f.position, stand(map::CENTRE)) {
                    f.purse.crystals += 1;
                }
            }
            let bed = |t: usize| if self.beds[t] { "bed" } else { "no bed" };
            let mut lines: Vec<Text> = (0..TEAMS.len())
                .map(|t| text!("{}: {}", TEAMS[t].name, bed(t)).color(TEAMS[t].color))
                .collect();
            let p = f.purse;
            lines.push(text!("Iron {}  Crystals {}", p.iron, p.crystals));
            lines.push(text!("Wool {}  Health {}", p.wool, f.health));
            let _ = ctx.sidebar(*player, &text!("Lanternfall").color("gold"), &lines);
        }
    }
}
