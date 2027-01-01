//! The trade screen of a mob: what it shows of a plugin's offers, and picking one in its list.

use crate::model::item::{ItemStack, MerchantScreen};
use orewyn_shared::world::physics::Aabb;

use super::click::Trading;
use super::click::moves::fill;
use super::container::Kind;
use super::layout::{self, Open};
use super::shop::Shop;
use super::vehicle::FIRST_WINDOW;
use crate::kernel::entities::target_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Opens the trade screen of the mob `villager` for a player with no screen.
    pub(super) fn show_merchant(&mut self, player: EntityId, villager: EntityId) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let inventory = self.inventory(player);
        inventory.windows = (inventory.windows + 1) % 100;
        inventory.open = Some(Open {
            window: FIRST_WINDOW + inventory.windows,
            world,
            used: [0; 3],
            kind: Kind::Merchant(villager),
            at: Vec::new(),
            vehicle: None,
            free: true,
            claimed: false,
            choice: None,
        });
        self.show_window(player);
    }

    /// Whether another player has the screen of `villager` open.
    pub(crate) fn is_trading(&self, player: EntityId, villager: EntityId) -> bool {
        self.inventories.players.iter().any(|(other, i)| {
            let open = i.open.as_ref();
            *other != player && open.is_some_and(|o| o.kind == Kind::Merchant(villager))
        })
    }

    /// The box of the mob `villager`, if it is still there, alive and in the player's world.
    pub(crate) fn merchant_box(
        &self,
        player: EntityId,
        world: &str,
        villager: EntityId,
    ) -> Option<Aabb> {
        let e = self.entities.all.get(&villager)?;
        let there = self.members.get(&player).is_some_and(|w| w == world)
            && e.world() == world
            && !e.wounds.is_dying();
        let (width, height) = target_size(e.kind.info()?.name, e)?;
        there.then(|| Aabb::of_entity(e.position.into(), width, height))
    }

    /// The plugin's offers of the player's trade screen.
    fn shop_of(&self, player: EntityId) -> Option<&Shop> {
        self.inventories.players.get(&player)?.shop.as_ref()
    }

    /// The offers of the open screen, if it is a trade screen.
    pub(super) fn trading(&self, player: EntityId, open: Option<&Open>) -> Option<Trading> {
        let open = open?;
        if !matches!(open.kind, Kind::Merchant(_)) {
            return None;
        }
        let offers = self.shop_of(player)?.offers().to_vec();
        Some(Trading::new(offers, open.choice.map_or(0, usize::from)))
    }

    /// The list of a trade screen.
    pub(super) fn merchant_screen(
        &self,
        player: EntityId,
        open: Option<&Open>,
    ) -> Option<MerchantScreen> {
        matches!(open?.kind, Kind::Merchant(_)).then_some(())?;
        Some(self.shop_of(player)?.screen())
    }

    /// A click on an offer of the list: the payment in the slots goes back, and the inventory pays
    /// for the offer as far as it can.
    pub(crate) fn select_trade(&mut self, player: EntityId, index: u32) {
        let Some(open) = self.inventory(player).open.clone() else {
            return;
        };
        if !matches!(open.kind, Kind::Merchant(_)) || !self.still_valid(player, &open) {
            return;
        }
        let Some(trading) = self.trading(player, Some(&open)) else {
            return;
        };
        let Some(offer) = usize::try_from(index)
            .ok()
            .and_then(|i| trading.offers.get(i))
        else {
            return;
        };
        if let Some(open) = self.inventory(player).open.as_mut() {
            open.choice = u16::try_from(index).ok();
        }
        let layout = layout::of(Some(&open));
        let before = self.assemble(player, Some(&open), &layout);
        let mut slots = before.clone();
        let data = std::sync::Arc::clone(&self.inventories.data);
        // The two payment slots come first, then the result, then the inventory.
        let inventory: Vec<usize> = (3..layout.visible).collect();
        let mut back = inventory.clone();
        back.reverse();
        for at in 0..2 {
            let mut left: Option<ItemStack> = slots.get(at).and_then(|s| s.stack.clone());
            fill(&mut slots, &back, &mut left, &data.recipes);
            if let Some(slot) = slots.get_mut(at) {
                slot.stack = left;
            }
        }
        if slots.iter().take(2).all(|s| s.stack.is_none()) {
            let costs = [Some(&offer.cost), offer.cost_b.as_ref()];
            for (to, cost) in costs.into_iter().enumerate() {
                let Some(cost) = cost else { continue };
                pay(&mut slots, to, cost, &inventory);
            }
        }
        self.apply_slots(
            player,
            Some(&open),
            &layout,
            &before,
            &slots,
            (vec![], vec![]),
        );
    }
}

/// Moves what `cost` asks for from the slots of `from` into slot `to`, up to a full stack.
fn pay(slots: &mut [super::click::Slot], to: usize, cost: &ItemStack, from: &[usize]) {
    for &at in from {
        let held = slots.get(to).and_then(|s| s.stack.clone());
        let Some(stack) = slots.get(at).and_then(|s| s.stack.clone()) else {
            continue;
        };
        if !crate::model::item::is_cost(cost, &stack)
            || held.as_ref().is_some_and(|h| !h.same_as(&stack))
        {
            continue;
        }
        let have = held.map_or(0, |h| h.count);
        let max = stack.kind.max_stack;
        let moved = max.saturating_sub(have).min(stack.count);
        if let Some(slot) = slots.get_mut(to) {
            slot.stack = stack.with_count(have + moved);
        }
        if let Some(slot) = slots.get_mut(at) {
            slot.stack = stack.with_count(stack.count - moved);
        }
        if have + moved >= max {
            break;
        }
    }
}
