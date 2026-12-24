//! `test:board`: shows each player who joins a sidebar and a team, changes
//! both 5 ticks later and takes both away 10 ticks later.

use orewyn::prelude::*;
use orewyn::satchel::fx::{Color, Data, Frame, Particle};
use orewyn::satchel::geom::Vec3;

use crate::joined;

fn red(member: &str) -> Team {
    Team::new()
        .prefix(text!("[Red] ").color("red"))
        .color("red")
        // Listed twice on purpose: the client must be told the name once.
        .member(member)
        .member(member)
}

#[orewyn::plugin(id = "test:board")]
#[derive(Default)]
pub struct Board {
    shown: Vec<(PlayerHandle, u64)>,
}

#[orewyn::handlers(id = "test:board")]
impl Board {
    #[orewyn::on_world("orewyn:world/player-entered")]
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

    #[orewyn::tick]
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

/// `test:team-move`: moves a member from one team to another and back, and
/// each time drops it from the team that no longer has it.
#[orewyn::plugin(id = "test:team-move")]
pub struct TeamMove;

#[orewyn::handlers(id = "test:team-move")]
impl TeamMove {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) {
            return;
        }
        let ann = Team::new().member("Ann");
        for (name, team) in [
            ("a", &ann),
            ("b", &ann),
            ("a", &Team::new()),
            ("a", &ann),
            ("b", &Team::new()),
        ] {
            let _ = ctx.team(event.player, name, team);
        }
    }
}

/// `test:particles`: shows each player who joins 20 flames around a point,
/// drops a particle that needs options, and refuses a count that is too high.
/// Then shows one frame with options and a velocity, and a block that does
/// not exist.
#[orewyn::plugin(id = "test:particles")]
pub struct Particles;

#[orewyn::handlers(id = "test:particles")]
impl Particles {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) {
            return;
        }
        let p = event.player;
        let _ = ctx.particle(p, "minecraft:flame", [1.5, 65.0, 2.5], [0.5, 1.0, 0.5], 20);
        let _ = ctx.particle(p, "dust", [1.5, 65.0, 2.5], [0.0; 3], 1);
        if let Err(e) = ctx.particle(p, "flame", [0.0, 64.0, 0.0], [0.0; 3], 5000) {
            let _ = ctx.tell(p, &format!("refused: {e}"));
        }
        let _ = ctx.show(p, &frame());
        let mut nowhere = Frame::new();
        let block = Particle::with("block", Data::Block(u32::MAX));
        nowhere.push(&block, Vec3::default(), Vec3::default());
        if let Err(e) = ctx.show(p, &nowhere) {
            let _ = ctx.tell(p, &format!("refused: {e}"));
        }
    }
}

/// A red dust, a flame that moves up and a flame with options it cannot take.
fn frame() -> Frame {
    let mut frame = Frame::new();
    let still = Vec3::default();
    let dust = Particle::dust(Color::hex(0xff_0000), 2.0);
    frame.push(&dust, Vec3::new(1.5, 66.0, 2.5), still);
    let flame = Particle::new("flame");
    frame.push(&flame, Vec3::new(2.5, 66.0, 2.5), Vec3::new(0.0, 0.5, 0.0));
    let wrong = Particle::with("flame", Data::Delay(1));
    frame.push(&wrong, still, still);
    frame
}
