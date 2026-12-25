//! The menu of `test:station` with slots that a player may fill.

use orewyn::prelude::*;

/// Slots 3 and 4 are open; the paper in slot 0 reads them, the one in slot 7 closes the
/// menu and the one in slot 8 closes slot 4.
pub fn menu(second: bool) -> Menu {
    let button = |name: &str| MenuItem::new("paper").name(Text::plain(name));
    let menu = Menu::new(1, text!("Slots"))
        .item(0, button("Read"))
        .item(7, button("Close"))
        .item(8, button("Fewer"))
        .open_slot(3);
    if second { menu.open_slot(4) } else { menu }
}

/// What a click on one of the buttons does.
pub fn clicked(ctx: &mut Ctx, click: &PlayerMenuClick) {
    if click.plugin != "test:station" {
        return;
    }
    match click.slot {
        0 => {
            let held = ctx.menu_items(click.player, 1).unwrap_or_default();
            let held: Vec<String> = held
                .iter()
                .map(|(slot, item)| format!("{slot}={}", item.amount()))
                .collect();
            let _ = ctx.tell(click.player, &format!("held [{}]", held.join(" ")));
        }
        7 => {
            let _ = ctx.close_menu(click.player, 1);
        }
        8 => {
            let _ = ctx.open_menu(click.player, 1, &menu(false));
        }
        _ => {}
    }
}
