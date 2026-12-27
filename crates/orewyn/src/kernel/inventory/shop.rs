//! The trade screen that a plugin opens on a mob. The kernel holds the offers,
//! moves the items as on a villager's screen, counts the uses and tells the plugin what
//! the player took ([ADR-0724](../../../../docs/adr/ADR-0724-plugins-open-the-trade-screen-of-a-mob.md)).

use crate::model::item::{MerchantScreen, Offer};
use crate::model::{ClientAction, GameMode, MenuId, MenuTrade, Text, TradeMenu, Trader};

use super::container::Kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::EntityKey;

/// The offers of an open trade screen of a plugin.
#[derive(Debug)]
pub(crate) struct Shop {
    menu: TradeMenu,
    /// Whether its close is the plugin's doing, which raises no `menu-closed`.
    quiet: bool,
}

impl Shop {
    pub(super) fn id(&self) -> &MenuId {
        &self.menu.id
    }

    pub(super) fn title(&self) -> &Text {
        &self.menu.title
    }

    pub(super) fn offers(&self) -> &[Offer] {
        &self.menu.offers
    }

    pub(super) fn screen(&self) -> MerchantScreen {
        MerchantScreen {
            offers: self.menu.offers.clone(),
            level: self.menu.level,
            xp: self.menu.xp,
        }
    }

    pub(super) fn hush(&mut self) {
        self.quiet = true;
    }
}

/// Takes the offers away as their screen closes: the menu that `menu-closed` has to name.
pub(super) fn take(shop: &mut Option<Shop>) -> Option<MenuId> {
    shop.take().filter(|s| !s.quiet).map(|s| s.menu.id)
}

impl State {
    /// The entity that `menu` is opened on.
    fn trader(&self, menu: &TradeMenu, world: &str) -> Option<EntityId> {
        match menu.mob {
            Trader::Own(number) => {
                let key = EntityKey {
                    plugin: menu.id.plugin.clone(),
                    world: world.to_owned(),
                    number,
                };
                self.entities.owned.get(&key).copied()
            }
            Trader::Any(uuid) => self.any_by_uuid(uuid),
        }
    }

    /// Opens the trade screen of a mob, or changes the offers of the one that
    /// is open. Nothing happens when the mob cannot be traded with.
    pub(crate) fn open_shop(&mut self, player: EntityId, menu: TradeMenu) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let Some(mob) = self.trader(&menu, &world) else {
            return;
        };
        if self.deaths.is_dead(player)
            || self.mode_of(player) == GameMode::Spectator
            || self.is_trading(player, mob)
            || !self
                .merchant_box(player, &world, mob)
                .is_some_and(|hit| self.screen_reaches(player, hit))
        {
            return;
        }
        let same_number = self.menu_id(player) == Some(&menu.id);
        let inventory = self.inventory(player);
        // The open screen keeps its window and the payment in it. The client takes a new
        // title only with a new window.
        let shown = inventory.open.as_ref();
        let kept = shown.is_some_and(|o| o.kind == Kind::Merchant(mob))
            && inventory
                .shop
                .as_ref()
                .is_some_and(|s| s.menu.id == menu.id && s.menu.title == menu.title);
        if !kept {
            if same_number {
                super::plugin_menu::hush(inventory);
            }
            self.close_screen(player, false);
        }
        self.inventory(player).shop = Some(Shop { menu, quiet: false });
        if kept {
            self.show_window(player);
        } else {
            self.show_merchant(player, mob);
        }
    }

    /// Acts on what a click took on a trade screen. For a plugin's screen it keeps the
    /// uses and tells the plugin, and for a villager's it is [`State::traded`].
    pub(super) fn took_trade(
        &mut self,
        player: EntityId,
        villager: EntityId,
        offers: Vec<Offer>,
        done: &[usize],
    ) {
        let Some(shop) = self.inventory(player).shop.as_mut() else {
            self.traded(player, villager, offers, done);
            return;
        };
        shop.menu.offers.clone_from(&offers);
        let menu = shop.menu.id.clone();
        for offer in 0..offers.len() {
            let times = done.iter().filter(|&&i| i == offer).count();
            if times > 0 {
                let trade = MenuTrade {
                    menu: menu.clone(),
                    offer: u8::try_from(offer).unwrap_or(u8::MAX),
                    times: u16::try_from(times).unwrap_or(u16::MAX),
                };
                self.raise_screen(player, ClientAction::MenuTrade(trade));
            }
        }
    }
}
