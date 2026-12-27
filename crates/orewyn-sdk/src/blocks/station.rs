//! What a plugin answers for the station blocks that it claims with the hooks `smelt`,
//! `brew` and `enchant`. The instance keeps the screen, the slots, the hoppers, the fuel
//! and the progress. The plugin says what is made, how long it takes and what it costs.

use crate::items::Item;

/// What a claimed furnace, blast furnace, smoker or campfire makes (`#[orewyn::smelt]`). A
/// campfire gives no experience.
///
/// ```ignore
/// #[orewyn::smelt]
/// fn smelt(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, input: &Item) -> Option<Smelted> {
///     (input.id == "minecraft:cobblestone").then(|| Smelted {
///         becomes: Item::new("minecraft:diamond"),
///         time: 100,
///         experience: 1.0,
///     })
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Smelted {
    /// The stack that one item of the input becomes.
    pub becomes: Item,
    /// The ticks that it cooks, at least 1.
    pub time: u16,
    /// The experience that a player gets for it when they take the output, up to 1000.
    pub experience: f32,
}

/// What a claimed brewing stand makes (`#[orewyn::brew]`).
#[derive(Debug, Clone, PartialEq)]
pub struct Brewed {
    /// What each of the three bottles becomes. `None` leaves the bottle.
    pub bottles: [Option<Item>; 3],
    /// The ticks of the brew, at least 1.
    pub time: u16,
}

/// One button of a claimed enchanting table (`#[orewyn::enchant_offers]`).
///
/// The client lets a player press button `n` (1 to 3) only with `n` lapis lazuli and the
/// level [`needs`](Self::needs). Thus a press that takes less still asks for that much.
#[derive(Debug, Clone, PartialEq)]
pub struct EnchantOffer {
    /// The level that the player needs, at least 1. The button shows it.
    pub needs: u32,
    /// The levels that the press takes.
    pub levels: u32,
    /// The lapis lazuli that the press takes.
    pub lapis: u8,
    /// What the item becomes. The button names its first enchantment.
    pub becomes: Item,
}
