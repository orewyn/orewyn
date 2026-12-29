//! What a plugin answers for the station blocks that it claims. The hooks are `smelt`, `brew`,
//! `enchant`, `smith`, `forge`, `grind`, `weave`, `chart`, `beacon`, `conduit` and `loot`. The
//! instance keeps the screen, the slots, the hoppers, the fuel, the progress, the pyramid and
//! the frame. The plugin says what is made, how long it takes and what it costs. It also says
//! what a beacon or conduit gives to whom.

use alloc::string::String;

use crate::Vec3;
use crate::handles::PlayerHandle;
use crate::items::Item;
use crate::loot::ContainerLoot;

/// What a claimed container with a loot table is asked about (`#[orewyn::fill_loot]`). It is
/// about to be filled: a player opens it, or a hopper or dropper uses it. It also asks when the
/// container breaks or a plugin writes to it.
///
/// Return what to fill it with, or `None` to leave it unfilled. Return [`asked`](Self::asked)
/// to fill it as it is. A claim names the container block, such as `minecraft:chest`. For a
/// cart or chest boat it names the type, such as `minecraft:chest_minecart`.
///
/// ```ignore
/// #[orewyn::fill_loot]
/// fn fill_loot(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, fill: &ContainerFill) -> Option<ContainerLoot> {
///     Some(ContainerLoot { luck: fill.asked.luck + 1.0, ..fill.asked.clone() })
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerFill {
    /// The type of the cart or boat, or `None` for a block.
    pub vehicle: Option<String>,
    /// The player who opened it, if one did.
    pub opener: Option<PlayerHandle>,
    /// The table and seed of the container, with the luck of the opener.
    pub asked: ContainerLoot,
}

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

/// What a claimed anvil is asked about (`#[orewyn::forge]`).
#[derive(Debug, Clone, PartialEq)]
pub struct Forging {
    /// Who has the anvil open.
    pub player: PlayerHandle,
    /// Whether the player pays no levels.
    pub creative: bool,
    /// The first slot, with its count. A take uses all of it.
    pub input: Item,
    /// The second slot.
    pub addition: Option<Item>,
    /// What the player typed in the name field. It can be empty.
    pub name: String,
}

/// What a claimed anvil makes. The instance keeps the screen. It takes the levels and it wears
/// the anvil.
///
/// ```ignore
/// #[orewyn::forge]
/// fn forge(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, on: &Forging) -> Option<Forged> {
///     (on.input.id() == "minecraft:stick").then(|| Forged {
///         becomes: Item::new("minecraft:blaze_rod"),
///         levels: 2,
///         used: 0,
///     })
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Forged {
    /// The result.
    pub becomes: Item,
    /// The levels that a take costs, at least 1. From 40 levels, a client shows "Too
    /// Expensive!". The player can still take the result.
    pub levels: u32,
    /// How many items of the addition a take uses. With 0, all of them stay.
    pub used: u8,
}

/// What a claimed grindstone makes (`#[orewyn::grind]`). The instance keeps the screen, and
/// it takes only items that wear or have an enchantment. A take uses up both slots whole.
///
/// ```ignore
/// #[orewyn::grind]
/// fn grind(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, items: &[Option<Item>; 2]) -> Option<Ground> {
///     let sword = items[0].as_ref()?;
///     (sword.id() == "minecraft:iron_sword").then(|| Ground {
///         becomes: Item::new("minecraft:iron_sword"),
///         experience: 5,
///     })
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    /// The result.
    pub becomes: Item,
    /// The points of experience that a take drops as orbs at the block, at most 1000.
    pub experience: u32,
}

/// What a claimed cartography table does with its map (`#[orewyn::chart]`). The instance
/// keeps the maps: it shows no result for a map that the save does not hold, or that cannot
/// be scaled or locked.
///
/// ```ignore
/// #[orewyn::chart]
/// fn chart(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, items: &[Option<Item>; 2]) -> Option<Charted> {
///     let beside = items[1].as_ref()?;
///     (beside.id() == "minecraft:paper").then_some(Charted::Scale)
/// }
/// ```
// closed: the three things that a cartography table does with a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charted {
    /// Two of the map.
    Copy,
    /// A new map at the next scale.
    Scale,
    /// A new map that is locked.
    Lock,
}

/// An active beacon with a clear beam (`#[orewyn::beacon]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beacon {
    /// The layers of its pyramid, 1 to 4.
    pub layers: u8,
    /// The power that a player paid for first, such as `speed`.
    pub primary: Option<String>,
    /// The second one.
    pub secondary: Option<String>,
}

/// A living player near a beacon or conduit who is not a spectator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nearby {
    /// Who.
    pub player: PlayerHandle,
    /// Where the player's feet are.
    pub feet: Vec3,
    /// Whether the player is in water or rain.
    pub wet: bool,
}

/// One effect for one player of those that a beacon or conduit was told of.
///
/// ```
/// use orewyn::blocks::{Gift, Nearby};
///
/// /// Speed II for 11 seconds for everyone near.
/// fn speed(near: &[Nearby]) -> Vec<Gift> {
///     near.iter()
///         .map(|n| Gift::new(n.player, "speed", 1, 220))
///         .collect()
/// }
/// # let _ = speed;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gift {
    /// Who gets it.
    pub player: PlayerHandle,
    /// The effect, such as `speed`, with or without `minecraft:`.
    pub effect: String,
    /// The level minus one.
    pub amplifier: u8,
    /// The ticks that it lasts, 1 to 12,000. An instant effect acts once.
    pub duration: i32,
}

impl Gift {
    /// A gift of `effect` for `player`.
    #[must_use]
    pub fn new(player: PlayerHandle, effect: &str, amplifier: u8, duration: i32) -> Self {
        Self {
            player,
            effect: effect.into(),
            amplifier,
            duration,
        }
    }
}
