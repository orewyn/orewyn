//! `test:board`: shows each player who joins a sidebar and a team, changes
//! both 5 ticks later and takes both away 10 ticks later.

use loam::prelude::*;

use crate::joined;

fn red(member: &str) -> Team {
    Team::new()
        .prefix(text!("[Red] ").color("red"))
        .color("red")
        .member(member)
}

#[loam::plugin(id = "test:board")]
#[derive(Default)]
pub struct Board {
    shown: Vec<(PlayerHandle, u64)>,
}

#[loam::handlers(id = "test:board")]
impl Board {
    #[loam::on_world("loam:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let lines = [
            Text::plain("Kills: 3"),
            Text::plain("Arena 1"),
            Text::plain("Bye"),
        ];
        let title = text!("Arena").color("gold");
        if joined(event)
            && ctx.sidebar(event.player, &title, &lines).is_ok()
            && ctx.team(event.player, "red", &red("Steve")).is_ok()
        {
            self.shown.push((event.player, ctx.tick()));
        }
    }

    #[loam::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        let now = ctx.tick();
        let shown = core::mem::take(&mut self.shown);
        for (p, at) in shown {
            if now == at + 5 {
                let lines = [Text::plain("Kills: 4"), Text::plain("Arena 1")];
                let _ = ctx.sidebar(p, &text!("Arena").color("gold"), &lines);
                let _ = ctx.team(p, "red", &red("Ann"));
            }
            if now >= at + 10 {
                let _ = ctx.clear_sidebar(p);
                let _ = ctx.remove_team(p, "red");
            } else {
                self.shown.push((p, at));
            }
        }
    }
}
