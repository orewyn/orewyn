//! What the screen shows: the title, the sidebar, the departure countdown and the bell.

use alloc::format;

use orewyn::satchel::cooldowns::seconds;
use orewyn::prelude::*;
use orewyn::text::{Rgb, gradient, mini};

use super::board;

const BRASS: Rgb = Rgb(0xff, 0xd2, 0x7f);
const COPPER: Rgb = Rgb(0xc8, 0x6b, 0x3c);
/// The boss bar of the next airship.
const BAR: u32 = 1;

/// The seconds that each greeting stays on the billboard.
const GREETING_SECONDS: u64 = 3;
/// The ticks between two airships.
const CYCLE: u64 = seconds(60);

pub fn welcome(ctx: &mut Ctx, player: PlayerHandle, count: u32) {
    let title = gradient("orewyn skyport", &[BRASS, COPPER], 0);
    let sub = mini("<gray><i>Steam up. Cast off.</i></gray>");
    let _ = ctx.title(player, &title, &sub, [10, 50, 20]);
    let lines = [
        mini(&format!("<gray>Aboard:</gray> <gold>{count}</gold>")),
        Text::plain(""),
        mini("<yellow>Lectern</yellow> <gray>departures</gray>"),
        mini("<yellow>Bell</yellow> <gray>ring it</gray>"),
        mini("<yellow>Dock lamp</yellow> <gray>arena</gray>"),
        mini("<yellow>Swing</yellow> <gray>vent steam</gray>"),
    ];
    let _ = ctx.sidebar(player, &mini("<gold><b>Skyport</b></gold>"), &lines);
    countdown(ctx, player);
}

pub fn clear(ctx: &mut Ctx, player: PlayerHandle) {
    let _ = ctx.clear_sidebar(player);
    let _ = ctx.remove_boss_bar(player, BAR);
}

/// Once a second, moves the countdown to the next airship; at zero it casts off.
pub fn departure<'a>(
    ctx: &mut Ctx,
    world: Option<WorldHandle>,
    players: impl Iterator<Item = &'a PlayerHandle>,
) {
    let tick = ctx.tick();
    if !tick.is_multiple_of(seconds(1)) {
        return;
    }
    let gone = tick.is_multiple_of(CYCLE);
    let mut anyone = false;
    for player in players {
        anyone = true;
        countdown(ctx, *player);
        if gone {
            let _ = ctx.action_bar(*player, &Text::plain("All aboard! The airship casts off."));
        }
    }
    if let Some(world) = world.filter(|_| anyone) {
        board::countdown(ctx, world, seconds_left(tick));
        let second = tick / seconds(1);
        if second % GREETING_SECONDS == 0 {
            board::greet(ctx, world, second / GREETING_SECONDS);
        }
    }
}

/// The seconds to the next airship, from 1 to 60.
fn seconds_left(tick: u64) -> u64 {
    (CYCLE - tick % CYCLE) / seconds(1)
}

fn countdown(ctx: &mut Ctx, player: PlayerHandle) {
    let left = seconds_left(ctx.tick());
    let name = mini(&format!(
        "<gold>Next airship</gold> <gray>in</gray> <white>{left}s</white>"
    ));
    #[allow(clippy::cast_precision_loss, reason = "at most 60")]
    let progress = left as f32 / 60.0;
    let _ = ctx.boss_bar(player, BAR, &name, progress, BarColor::Yellow, 12);
}

pub fn bell<'a>(ctx: &mut Ctx, players: impl Iterator<Item = &'a PlayerHandle>) {
    for player in players {
        let _ = ctx.tell_styled(
            *player,
            &mini("<gold><b>CLANG!</b></gold> <gray>The town bell rings.</gray>"),
        );
    }
}
