//! The test plugin of the harness: it says what the scenario gave the player,
//! sets the player back, opens a menu, kicks who clicks its last slot and says
//! where the player went, and when it sprints.
#![no_std]

use orewyn::prelude::*;

/// Ticks from the join to the report of the position.
const REPORT_AFTER: u64 = 24;
/// A click on this slot of the menu kicks the player.
const KICK_SLOT: u8 = 8;

#[orewyn::plugin(id = "test:harness")]
#[derive(Default)]
struct Harness {
    joined: Vec<(PlayerHandle, u64)>,
}

#[orewyn::handlers(id = "test:harness")]
impl Harness {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !event.other_world.is_empty() {
            return;
        }
        let p = event.player;
        let _ = ctx.teleport(p, [3.5, 70.0, -2.5], [0.0, 0.0]);
        let menu = Menu::new(1, Text::plain("Pick")).item(2, MenuItem::new("stone"));
        let _ = ctx.open_menu(p, 7, &menu);
        self.joined.push((p, ctx.tick()));
    }

    #[orewyn::react("orewyn:player/menu-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuClick>) {
        let p = r.event.player;
        if r.event.slot == KICK_SLOT {
            let _ = ctx.kick(p, "you asked for it");
            return;
        }
        let _ = ctx.tell(p, &format!("picked {}", r.event.slot));
        // Said on a click: what a player sees while joining is not recorded.
        if let (Ok(info), Ok(level)) = (ctx.client_info(p), ctx.operator_level(p)) {
            let greeting = ctx.setting("greeting").unwrap_or_default();
            let channels = info.channels.join(" ");
            let _ = ctx.tell(
                p,
                &format!("{} [{channels}] op {level} {greeting}", info.brand),
            );
        }
    }

    #[orewyn::react("orewyn:player/toggle-sprint")]
    fn sprinted(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerToggleSprint>) {
        let _ = ctx.tell(r.event.player, &format!("sprint {}", r.event.sprinting));
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        let now = ctx.tick();
        let Some(here) = ctx.query("here") else {
            return;
        };
        let rows: Vec<(PlayerHandle, [u8; 40])> = here
            .players()
            .zip(here.column::<[u8; 40]>("host:player/position").iter())
            .collect();
        let joined = core::mem::take(&mut self.joined);
        for (p, at) in joined {
            if now < at + REPORT_AFTER {
                self.joined.push((p, at));
                continue;
            }
            if let Some((_, row)) = rows.iter().find(|(h, _)| *h == p) {
                let x = f64::from_le_bytes(row[8..16].try_into().unwrap_or([0; 8]));
                let _ = ctx.tell(p, &format!("x {x}"));
            }
        }
    }
}
