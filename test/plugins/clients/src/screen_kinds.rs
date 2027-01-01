//! The test plugins of the other menu screens, the anvil's text field and the stations.

use orewyn::prelude::*;

use crate::{joined, open_slots};

const KINDS: [Screen; 16] = [
    Screen::Grid,
    Screen::Hopper,
    Screen::ShulkerBox,
    Screen::Anvil,
    Screen::Furnace,
    Screen::BlastFurnace,
    Screen::Smoker,
    Screen::BrewingStand,
    Screen::Crafting,
    Screen::Enchantment,
    Screen::Grindstone,
    Screen::Smithing,
    Screen::Stonecutter,
    Screen::Loom,
    Screen::CartographyTable,
    Screen::Beacon,
];

/// The slots of each screen of [`KINDS`].
const SLOTS: [u8; 16] = [9, 5, 27, 3, 3, 3, 3, 5, 10, 2, 3, 4, 2, 4, 3, 1];

fn kind(at: usize) -> Option<Menu> {
    let last = MenuItem::new("stone").count(1);
    Some(Menu::on(*KINDS.get(at)?, text!("Kind")).item(SLOTS[at] - 1, last))
}

/// Opens each screen after the other: a click brings the next.
#[orewyn::plugin(id = "test:kinds")]
#[derive(Default)]
pub struct Kinds {
    at: usize,
}

#[orewyn::handlers(id = "test:kinds")]
impl Kinds {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event)
            && let Some(menu) = kind(0)
        {
            let _ = ctx.open_menu(event.player, 1, &menu);
        }
    }

    #[orewyn::react("orewyn:player/menu-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuClick>) {
        if r.event.plugin != "test:kinds" {
            return;
        }
        self.at += 1;
        if let Some(menu) = kind(self.at) {
            let _ = ctx.open_menu(r.event.player, 1, &menu);
        }
    }
}

fn rename(result: Option<&str>) -> Menu {
    let paper = |name: &str| MenuItem::new("paper").name(Text::plain(name));
    let menu = Menu::on(Screen::Anvil, text!("Rename")).item(0, paper("Name"));
    match result {
        Some(name) => menu.item(2, paper(name)),
        None => menu,
    }
}

/// An anvil that shows what the player types as its result, and says it.
#[orewyn::plugin(id = "test:anvil")]
pub struct Anvil;

#[orewyn::handlers(id = "test:anvil")]
impl Anvil {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event) {
            let _ = ctx.open_menu(event.player, 1, &rename(None));
        }
    }

    #[orewyn::react("orewyn:player/menu-text")]
    fn typed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuText>) {
        let t = &r.event;
        if t.plugin == "test:anvil" {
            let _ = ctx.tell(t.player, &format!("typed {} {}", t.menu, t.text));
            let _ = ctx.open_menu(t.player, 1, &rename(Some(&t.text)));
        }
    }

    #[orewyn::react("orewyn:player/answer-refused")]
    fn refused(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerAnswerRefused>) {
        let a = &r.event;
        if a.plugin == "test:anvil" {
            let _ = ctx.tell(a.player, &format!("refused {:?}", a.screen));
        }
    }
}

/// Opens a station when the player selects hotbar slot 1, 2 or 3, and the menu of
/// [`open_slots`] on slot 4.
#[orewyn::plugin(id = "test:station")]
pub struct Stations;

#[orewyn::handlers(id = "test:station")]
impl Stations {
    #[orewyn::react("orewyn:player/held-slot")]
    fn held(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerHeldSlot>) {
        let station = match r.event.slot {
            1 => Station::Crafting,
            2 => Station::EnderChest,
            3 => Station::Stonecutter,
            4 => {
                let _ = ctx.open_menu(r.event.player, 1, &open_slots::menu(true));
                return;
            }
            _ => return,
        };
        let _ = ctx.open_station(r.event.player, station);
    }

    #[orewyn::react("orewyn:player/menu-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuClick>) {
        open_slots::clicked(ctx, &r.event);
    }

    #[orewyn::react("orewyn:player/menu-closed")]
    fn closed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuClosed>) {
        if r.event.plugin == "test:station" {
            let _ = ctx.tell(r.event.player, "closed");
        }
    }
}
