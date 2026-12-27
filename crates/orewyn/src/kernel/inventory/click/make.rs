//! What the station of a screen makes of its inputs.

use crate::model::item::{ItemStack, Made};

/// What the plugin of a claimed smithing table says it makes.
pub(crate) struct Smithed {
    /// The inputs that it was asked about.
    pub inputs: [Option<ItemStack>; 3],
    pub result: Option<ItemStack>,
}

impl Smithed {
    /// The answer, if `grid` holds the items that were asked about, however many of each.
    pub(super) fn made(&self, grid: &[Option<&ItemStack>]) -> Option<Made> {
        let same = |(a, b): (Option<&ItemStack>, Option<&ItemStack>)| match (a, b) {
            (Some(a), Some(b)) => a.same_as(b),
            (a, b) => a.is_none() && b.is_none(),
        };
        let inputs = self.inputs.iter().map(Option::as_ref);
        let asked = inputs.zip(grid.iter().copied()).all(same);
        self.result.clone().filter(|_| asked).map(Made::from)
    }
}

/// What the plugin of a claimed grindstone says it makes.
pub(crate) struct Ground {
    /// The stacks that it was asked about.
    pub inputs: [Option<ItemStack>; 2],
    pub result: Option<ItemStack>,
    /// What a take of the result drops.
    pub experience: u32,
}

impl Ground {
    /// The answer, if `grid` holds exactly the stacks that were asked about.
    pub(super) fn made(&self, grid: &[Option<&ItemStack>]) -> Option<Made> {
        let inputs = self.inputs.iter().map(Option::as_ref);
        let asked = inputs.eq(grid.iter().copied());
        self.result.clone().filter(|_| asked).map(Made::from)
    }
}

/// How a grid makes its output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Make {
    /// A crafting grid this wide, 2 or 3.
    Craft(usize),
    /// A stonecutter, with the chosen recipe.
    Cut(Option<u16>),
    /// A cartography table.
    Chart,
    /// A smithing table.
    Smith,
    /// A grindstone.
    Grind,
    /// A loom, with the chosen pattern.
    Weave(Option<u16>),
    /// An anvil.
    Anvil,
    /// A villager's screen.
    Trade,
}

impl Make {
    /// How many slots it takes from.
    pub(crate) const fn inputs(self) -> usize {
        match self {
            Self::Craft(width) => width * width,
            Self::Cut(_) => 1,
            Self::Chart | Self::Grind | Self::Anvil | Self::Trade => 2,
            Self::Smith | Self::Weave(_) => 3,
        }
    }
}
