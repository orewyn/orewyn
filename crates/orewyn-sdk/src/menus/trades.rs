//! The trade screen of a mob: the offers that a plugin makes and states again when they
//! change.

use alloc::vec::Vec;

use super::MenuItem;
use crate::text::Text;

/// One offer of a [`TradeMenu`].
#[derive(Debug, Clone, PartialEq)]
pub struct Trade {
    pub(super) cost: MenuItem,
    pub(super) second: Option<MenuItem>,
    pub(super) result: MenuItem,
    pub(super) uses: u32,
    pub(super) max_uses: u32,
    pub(super) xp: u32,
    pub(super) demand: i32,
    pub(super) special_price: i32,
    pub(super) price_multiplier: f32,
}

impl Trade {
    /// An offer that sells `result` for `cost`, 16 times.
    #[must_use]
    pub const fn new(cost: MenuItem, result: MenuItem) -> Self {
        Self {
            cost,
            second: None,
            result,
            uses: 0,
            max_uses: 16,
            xp: 0,
            demand: 0,
            special_price: 0,
            price_multiplier: 0.0,
        }
    }

    /// A second thing that is paid.
    #[must_use]
    pub fn second(mut self, cost: MenuItem) -> Self {
        self.second = Some(cost);
        self
    }

    /// How often it was taken and how often it can be taken. It is closed at the most.
    #[must_use]
    pub const fn uses(mut self, uses: u32, max_uses: u32) -> Self {
        self.uses = uses;
        self.max_uses = max_uses;
        self
    }

    /// The experience of the trader for one trade, which the client shows on the level bar.
    #[must_use]
    pub const fn xp(mut self, xp: u32) -> Self {
        self.xp = xp;
        self
    }

    /// Moves the price of the first cost as vanilla does. It adds the demand times the
    /// multiplier times the count, where that is above 0, and then `special_price`. A
    /// screen shows the old price struck out. The price stays from 1 to a full stack.
    #[must_use]
    pub const fn price(mut self, demand: i32, multiplier: f32, special_price: i32) -> Self {
        self.demand = demand;
        self.price_multiplier = multiplier;
        self.special_price = special_price;
        self
    }
}

/// The trade screen of a mob, which [`Ctx::open_trades`](crate::Ctx::open_trades) shows.
///
/// ```
/// use orewyn::prelude::*;
///
/// let bread = Trade::new(MenuItem::new("emerald"), MenuItem::new("bread").count(6));
/// let menu = TradeMenu::new(text!("Baker")).level(1, 0).trade(bread.uses(0, 12).xp(2));
/// # let _ = menu;
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct TradeMenu {
    pub(super) title: Text,
    pub(super) trades: Vec<Trade>,
    pub(super) level: u8,
    pub(super) xp: u32,
}

impl TradeMenu {
    /// A screen with no offer and no level bar.
    #[must_use]
    pub const fn new(title: Text) -> Self {
        Self {
            title,
            trades: Vec::new(),
            level: 0,
            xp: 0,
        }
    }

    /// Adds an offer to the end of the list. A screen has 1 to 64.
    #[must_use]
    pub fn trade(mut self, trade: Trade) -> Self {
        self.trades.push(trade);
        self
    }

    /// Shows the level bar: the trader's level, 1 to 5, and its experience.
    #[must_use]
    pub const fn level(mut self, level: u8, xp: u32) -> Self {
        self.level = level;
        self.xp = xp;
        self
    }
}
