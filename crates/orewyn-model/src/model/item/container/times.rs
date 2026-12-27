//! The timers of the block entities that work.

/// The timers of a furnace, in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct FurnaceTimes {
    /// How long the fuel still burns.
    pub lit: u16,
    /// How long that fuel burns in all.
    pub lit_total: u16,
    /// How long the input has cooked.
    pub cooked: u16,
    /// How long it has to cook.
    pub cook_total: u16,
}

/// The timers of a brewing stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct BrewingTimes {
    /// How long the brewing still takes.
    pub brew_time: u16,
    /// How long it takes in all.
    pub total_brew_time: u16,
    /// How many brews the fuel that is left gives.
    pub fuel: u16,
    /// How many that fuel gave in all.
    pub total_fuel: u16,
}

/// How far the food on one place of a campfire is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct CookingSlot {
    /// How long it has cooked.
    pub cooked: u16,
    /// How long it has to cook; 0 for food that is done, or a place without food.
    pub total: u16,
}
