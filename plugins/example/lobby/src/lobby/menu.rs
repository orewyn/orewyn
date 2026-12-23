//! The departures board: a menu that takes a player to one of the island's sights.

use orewyn::prelude::*;
use orewyn::text::mini;

use crate::layout::STOPS;

const NUMBER: u32 = 1;
/// The slot of the first stop; the others follow two apart.
const FIRST: u8 = 10;

pub fn open(ctx: &mut Ctx, player: PlayerHandle) {
    let mut menu = Menu::new(3, mini("<dark_red>Departures</dark_red>"));
    for (slot, (item, name, ..)) in (FIRST..).step_by(2).zip(STOPS) {
        let item = match item {
            "clock" => "clock",
            "cauldron" => "cauldron",
            "spyglass" => "spyglass",
            _ => "compass",
        };
        menu = menu.item(
            slot,
            MenuItem::new(item).name(mini(&alloc::format!("<gold>{name}</gold>"))),
        );
    }
    let _ = ctx.open_menu(player, NUMBER, &menu);
}

pub fn click(ctx: &mut Ctx, event: &PlayerMenuClick) {
    let stop = (FIRST..)
        .step_by(2)
        .zip(STOPS)
        .find(|(slot, _)| *slot == event.slot);
    if let Some((_, (_, _, at, yaw))) = stop {
        let _ = ctx.close_menu(event.player, NUMBER);
        let _ = ctx.teleport(event.player, [at.x, at.y, at.z], [yaw, 0.0]);
    }
}
