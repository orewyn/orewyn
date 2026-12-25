//! Working stations that a plugin opens with no block behind them.

use crate::model::Station;

use super::cart::FIRST_WINDOW;
use super::container::Kind;
use super::layout::Open;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Opens a working station for a plugin, with no block: what it holds goes back to the
    /// player when it closes, and no `container-open` or `container-close` is raised.
    pub(crate) fn open_station(&mut self, player: EntityId, station: Station) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        self.close_screen(player, false);
        let inventory = self.inventory(player);
        inventory.windows = (inventory.windows + 1) % 100;
        inventory.open = Some(Open {
            window: FIRST_WINDOW + inventory.windows,
            world,
            used: [0; 3],
            kind: match station {
                Station::Crafting => Kind::Crafting,
                Station::Stonecutter => Kind::Stonecutter,
                Station::Cartography => Kind::Cartography,
                Station::Smithing => Kind::Smithing,
                Station::EnderChest => Kind::Ender,
            },
            at: Vec::new(),
            cart: None,
            free: true,
            choice: None,
        });
        self.show_window(player);
    }
}
