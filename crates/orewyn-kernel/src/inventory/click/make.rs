//! What the station of a screen makes of its inputs.

use crate::kernel::claims::Charted;
use crate::model::item::{ItemStack, Made, Maps};

/// What the plugins of the claimed station of a screen say that it makes.
#[derive(Default)]
pub(crate) struct Claimed {
    pub smithed: Option<AnyCount>,
    pub ground: Option<Ground>,
    pub woven: Option<AnyCount>,
    pub charting: Option<Charting>,
    pub crafted: Option<Crafting>,
}

/// What plugins say a crafting grid makes that no recipe takes.
pub(crate) struct Crafting {
    /// The grid that they were asked about.
    pub inputs: Vec<Option<ItemStack>>,
    pub made: Made,
}

impl Crafting {
    /// The answer, if `grid` holds the items that were asked about, however many of each.
    pub(super) fn made(&self, grid: &[Option<&ItemStack>]) -> Option<Made> {
        let asked = self.inputs.len() == grid.len() && same_kinds(&self.inputs, grid);
        asked.then(|| self.made.clone())
    }
}

/// A result that holds for its inputs in any number: of a claimed smithing table or loom.
pub(crate) struct AnyCount {
    /// The inputs that it was asked about.
    pub inputs: [Option<ItemStack>; 3],
    pub result: Option<ItemStack>,
}

impl AnyCount {
    /// The answer, if `grid` holds the items that were asked about, however many of each.
    pub(super) fn made(&self, grid: &[Option<&ItemStack>]) -> Option<Made> {
        let asked = same_kinds(&self.inputs, grid);
        self.result.clone().filter(|_| asked).map(Made::from)
    }
}

fn same_kinds(asked: &[Option<ItemStack>], grid: &[Option<&ItemStack>]) -> bool {
    let same = |(a, b): (Option<&ItemStack>, Option<&ItemStack>)| match (a, b) {
        (Some(a), Some(b)) => a.same_as(b),
        (a, b) => a.is_none() && b.is_none(),
    };
    let asked = asked.iter().map(Option::as_ref);
    asked.zip(grid.iter().copied()).all(same)
}

/// What the plugin of a claimed cartography table says it does.
pub(crate) struct Charting {
    /// The map and what is beside it, as asked about.
    pub inputs: [Option<ItemStack>; 2],
    pub answer: Option<Charted>,
}

impl Charting {
    /// The output, if `grid` still holds what was asked about. `maps` refuses what the map
    /// of the save cannot take.
    pub(super) fn made(&self, grid: &[Option<&ItemStack>], maps: &dyn Maps) -> Option<Made> {
        if !same_kinds(&self.inputs, grid) {
            return None;
        }
        let map = grid.first().copied().flatten()?;
        match self.answer? {
            Charted::Copy => maps.saved(map).then(|| map.with_count(2)).flatten(),
            Charted::Change(change) => maps.offer(map, change),
        }
        .map(Made::from)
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
    /// A loom.
    Weave,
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
            Self::Smith | Self::Weave => 3,
        }
    }
}
