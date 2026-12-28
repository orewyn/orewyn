//! Taking the result of a merchant's screen: the offer that the payment meets, what it costs
//! and how often it was taken (`MerchantContainer` and `MerchantResultSlot` in 26.4.1).

use crate::model::item::{ItemStack, Offer};

use super::Board;

/// The offers of the screen while a click is worked out.
pub(crate) struct Trading {
    pub offers: Vec<Offer>,
    /// The offer that the player picked in the list; 0 for none, as in vanilla.
    pub picked: usize,
    /// The offers that the click took, one entry for each time.
    pub done: Vec<usize>,
    /// The offer that the payment meets now.
    active: Option<usize>,
}

impl Trading {
    pub(crate) fn new(offers: Vec<Offer>, picked: usize) -> Self {
        Self {
            offers,
            picked,
            done: Vec::new(),
            active: None,
        }
    }

    /// The offer that `a` and `b` pay for: the picked one, or with none picked the first.
    fn meets(&self, a: Option<&ItemStack>, b: Option<&ItemStack>) -> Option<usize> {
        let (a, b) = if a.is_none() { (b, None) } else { (a, b) };
        let find = |a, b| {
            if self.picked > 0 && self.picked < self.offers.len() {
                let picked = self.offers.get(self.picked)?;
                return picked.paid_by(a, b).then_some(self.picked);
            }
            self.offers.iter().position(|o| o.paid_by(a, b))
        };
        let stocked = |i: &usize| self.offers.get(*i).is_some_and(|o| !o.out_of_stock());
        // The other way round, as the two slots may be filled either way.
        find(a, b)
            .filter(stocked)
            .or_else(|| find(b, a).filter(stocked))
    }
}

impl Board<'_> {
    /// What the payment in the two slots from `first` buys.
    pub(super) fn offered(&mut self, first: usize) -> Option<ItemStack> {
        let stack = |i: usize| self.slots.get(i).and_then(|s| s.stack.as_ref());
        let trading = self.trade.as_mut()?;
        trading.active = trading.meets(stack(first), stack(first + 1));
        let offer = trading.offers.get(trading.active?)?;
        Some(offer.result.clone())
    }

    /// Takes the price from the payment slots and counts one use of the offer.
    pub(super) fn consume_trade(&mut self, first: usize) {
        let made = self.made.take();
        let Some(trading) = self.trade.as_mut() else {
            return;
        };
        let Some(index) = trading.active.take() else {
            return;
        };
        let Some(offer) = trading.offers.get_mut(index) else {
            return;
        };
        let stack = |i: usize| self.slots.get(i).and_then(|s| s.stack.as_ref());
        let straight = offer.paid_by(stack(first), stack(first + 1));
        let (a, b) = if straight {
            (first, first + 1)
        } else {
            (first + 1, first)
        };
        let costs = [
            (a, offer.price()),
            (b, offer.cost_b.as_ref().map_or(0, |c| c.count)),
        ];
        offer.uses += 1;
        trading.done.push(index);
        for (at, count) in costs {
            if count > 0
                && let Some(slot) = self.slots.get_mut(at)
            {
                slot.stack = slot
                    .stack
                    .take()
                    .and_then(|s| s.with_count(s.count.saturating_sub(count)));
            }
        }
        if let Some(made) = made {
            self.crafted = self.crafted.saturating_add(u32::from(made.stack.count));
            self.taken = self.taken.take().or(Some(made.stack));
        }
    }
}
