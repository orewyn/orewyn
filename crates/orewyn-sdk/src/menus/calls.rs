//! The calls that open, read and close menus.

use alloc::format;
use alloc::vec::Vec;

use super::{Menu, MenuItem, Station, TradeMenu};
use crate::ctx::Ctx;
use crate::data::EntityName;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::items::{pack, unpack};
use crate::world::host::menus::write;

impl Ctx {
    /// Opens a menu, or changes the one with this number that the player
    /// has open. Each plugin numbers its own menus. A player sees one menu
    /// at a time: the last call wins.
    ///
    /// # Errors
    ///
    /// When the handle is stale, a chest menu does not have 1 to 6 rows, or a
    /// slot is outside it. Also when a count is not 1 to 99, or an item does not exist
    /// or lies in an open slot. Also when an anvil has an open slot.
    pub fn open_menu(
        &mut self,
        player: PlayerHandle,
        number: u32,
        menu: &Menu,
    ) -> Result<(), Error> {
        let mut items = Vec::new();
        for (slot, item) in &menu.items {
            pack(&mut items, *slot, Some(item))?;
        }
        let title = menu.title.to_wire();
        let player = player.to_wit();
        Ok(match menu.screen {
            _ if !menu.open.is_empty() => {
                let screen = menu.screen.map_or_else(
                    || format!("generic_9x{}", menu.rows),
                    |screen| screen.name().into(),
                );
                write::open_with_slots(player, number, &screen, &title, &items, &menu.open)
            }
            Some(screen) => write::open_screen(player, number, screen.name(), &title, &items),
            None => write::open(player, number, menu.rows, &title, &items),
        }?)
    }

    /// Opens the trade screen of a mob in the player's world. Name it by its
    /// number, for a mob that this plugin spawned. Name any entity by its UUID,
    /// as [`EntityName::Uuid`](crate::data::EntityName), such as
    /// [`TargetEntity::uuid`](crate::events::TargetEntity) of a villager.
    ///
    /// The player pays and takes what is bought as on a villager's screen, and
    /// [`PlayerMenuTrade`](crate::events::PlayerMenuTrade) says what was bought.
    /// To change the offers of an open screen, call it again with the same number
    /// and mob. State the uses that each offer has by then.
    /// [`close_menu`](Self::close_menu) closes it.
    ///
    /// Nothing opens when there is no such mob or it has no hit box. The same goes
    /// for a player who is too far from it, dead or a spectator. A mob trades with
    /// one player at a time.
    ///
    /// # Errors
    ///
    /// When the handle is stale, or the screen has no offer or more than 64. Also
    /// when the level is above 5 or an item does not exist. Also when `mob` is the
    /// number of another plugin's mob.
    pub fn open_trades<'a>(
        &mut self,
        player: PlayerHandle,
        number: u32,
        mob: impl Into<EntityName<'a>>,
        menu: &TradeMenu,
    ) -> Result<(), Error> {
        let mut items = Vec::new();
        let mut offers = Vec::new();
        for trade in &menu.trades {
            pack(&mut items, 0, Some(&trade.cost))?;
            pack(&mut items, 1, trade.second.as_ref())?;
            pack(&mut items, 2, Some(&trade.result))?;
            for word in [
                trade.uses.to_le_bytes(),
                trade.max_uses.to_le_bytes(),
                trade.xp.to_le_bytes(),
                trade.demand.to_le_bytes(),
                trade.special_price.to_le_bytes(),
                trade.price_multiplier.to_le_bytes(),
            ] {
                offers.extend(word);
            }
        }
        let title = menu.title.to_wire();
        let player = player.to_wit();
        let (level, xp) = (menu.level, menu.xp);
        match mob.into() {
            EntityName::Spawned(None, mob) => {
                write::open_trades(player, number, mob, &title, &items, &offers, level, xp)?;
            }
            EntityName::Uuid(uuid) => {
                let uuid = format!("{uuid:032x}");
                write::open_trades_on(player, number, &uuid, &title, &items, &offers, level, xp)?;
            }
            EntityName::Spawned(Some(_), _) => {
                return Err(Error::new("name another plugin's mob by its UUID"));
            }
        }
        Ok(())
    }

    /// What the player put into the open slots of the menu with this number,
    /// as it is now, by slot. Empty when the player does not have it open.
    ///
    /// Read it on a click in the menu, such as on a button: the items go
    /// back to the player when the menu closes.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn menu_items(
        &mut self,
        player: PlayerHandle,
        number: u32,
    ) -> Result<Vec<(u8, MenuItem)>, Error> {
        unpack(&write::slot_items(player.to_wit(), number)?)
    }

    /// Opens a working station with no block. What lies in it goes back to
    /// the player when it closes. A click in it raises
    /// `orewyn:player/container-click` with no block.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn open_station(&mut self, player: PlayerHandle, station: Station) -> Result<(), Error> {
        Ok(write::open_station(player.to_wit(), station.name())?)
    }

    /// Closes the menu with this number, if the player has it open.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn close_menu(&mut self, player: PlayerHandle, number: u32) -> Result<(), Error> {
        Ok(write::close(player.to_wit(), number)?)
    }
}
