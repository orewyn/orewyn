//! What a plugin answers to a [`Question`](super::Question) of a station.

use super::Gift;
use crate::kernel::claims::ContainerChoice;
use crate::model::item::MapChange;

/// The answer, as the plugin gave it.
#[derive(Debug)]
pub enum Answer {
    /// To [`super::Question::Smelt`].
    Smelted(Option<Smelted>),
    /// To [`super::Question::Brew`].
    Brewed(Option<Brewed>),
    /// To [`super::Question::Offers`].
    Offers(Vec<Option<Offered>>),
    /// To [`super::Question::Smith`]: the result.
    Smithed(Option<Vec<u8>>),
    /// To [`super::Question::Forge`].
    Forged(Option<Reforged>),
    /// To [`super::Question::Craft`].
    Crafted(Option<CraftAnswer>),
    /// To [`super::Question::Grind`].
    Ground(Option<Reground>),
    /// To [`super::Question::Weave`]: the result.
    Woven(Option<Vec<u8>>),
    /// To [`super::Question::Chart`].
    Charted(Option<Charted>),
    /// To [`super::Question::Beacon`] and [`super::Question::Conduit`].
    Given(Vec<Gift>),
    /// To [`super::Question::FillLoot`]: what to fill with; `None` leaves the container.
    Loot(Option<ContainerChoice>),
}

/// What a cartography table does with its map.
#[derive(Debug, Clone, Copy)]
pub enum Charted {
    /// Two of the map.
    Copy,
    /// A new map that is a change of it.
    Change(MapChange),
}

/// What an anvil makes.
#[derive(Debug)]
pub struct Reforged {
    /// The result.
    pub becomes: Vec<u8>,
    /// The levels that taking it costs.
    pub levels: u32,
    /// The items of the second slot that a take uses up.
    pub used: u8,
}

/// What a crafting grid makes.
#[derive(Debug)]
pub struct CraftAnswer {
    /// The result.
    pub becomes: Vec<u8>,
    /// What stays in the grid, by cell.
    pub remainders: Vec<u8>,
}

/// What a grindstone makes.
#[derive(Debug)]
pub struct Reground {
    /// The result.
    pub becomes: Vec<u8>,
    /// The points of experience that taking it drops.
    pub experience: u32,
}

/// What a furnace makes.
#[derive(Debug)]
pub struct Smelted {
    /// What one item of the input becomes.
    pub becomes: Vec<u8>,
    /// The ticks that it cooks.
    pub time: u16,
    /// The experience for it.
    pub experience: f32,
}

/// What a brewing stand makes.
#[derive(Debug)]
pub struct Brewed {
    /// The bottles that change.
    pub bottles: Vec<u8>,
    /// The ticks of the brew.
    pub time: u16,
}

/// One button of an enchanting table.
#[derive(Debug)]
pub struct Offered {
    /// The level that the player needs.
    pub needs: u32,
    /// The levels that a press takes.
    pub levels: u32,
    /// The lapis lazuli that a press takes.
    pub lapis: u8,
    /// What the item becomes.
    pub becomes: Vec<u8>,
}
