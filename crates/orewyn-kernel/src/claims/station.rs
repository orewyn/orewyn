//! What a claimed station block asks its plugin, and what the plugin answers. Items cross
//! packed, and the kernel reads them.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::packed;

use super::ContainerChoice;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;
use crate::model::item::MapChange;
use orewyn_contracts::BlockHook;
use orewyn_contracts::contracts::Handle;

/// A question of a station.
#[derive(Debug)]
pub enum Question {
    /// What a furnace makes of one input.
    Smelt {
        /// The input, one item of it.
        input: Vec<u8>,
    },
    /// What a brewing stand makes of its bottles.
    Brew {
        /// The ingredient.
        ingredient: Vec<u8>,
        /// The bottle slots that hold something.
        bottles: Vec<u8>,
    },
    /// The three buttons of an enchanting table.
    Offers {
        /// Who has the table open.
        player: Handle,
        /// The item on the table.
        item: Vec<u8>,
        /// The player's enchantment seed.
        seed: u32,
    },
    /// What a smithing table makes.
    Smith {
        /// The slots that hold something, one item of each.
        items: Vec<u8>,
    },
    /// What an anvil makes.
    Forge {
        /// Who has the anvil open.
        player: Handle,
        /// Whether the player pays no levels.
        creative: bool,
        /// The first slot.
        input: Vec<u8>,
        /// The second slot; empty if it holds nothing.
        addition: Vec<u8>,
        /// What the player typed.
        name: String,
    },
    /// What a crafting grid makes that no recipe takes.
    Craft {
        /// One item of each filled cell, by cell.
        grid: Vec<u8>,
        /// The cells of a side, 2 or 3.
        width: u8,
    },
    /// What a grindstone makes.
    Grind {
        /// The slots that hold something, each with its count.
        items: Vec<u8>,
    },
    /// What a loom makes.
    Weave {
        /// The slots that hold something, one item of each.
        items: Vec<u8>,
        /// The ID of the chosen pattern.
        pattern: String,
    },
    /// What a cartography table does with a map.
    Chart {
        /// The map and what is beside it, one item of each.
        items: Vec<u8>,
    },
    /// What an active beacon gives.
    Beacon {
        /// The layers of its pyramid.
        layers: u8,
        /// The power that a player paid for first, without `minecraft:`.
        primary: Option<&'static str>,
        /// The second one.
        secondary: Option<&'static str>,
        /// The players near it.
        players: Vec<Nearby>,
    },
    /// What an active conduit gives.
    Conduit {
        /// The blocks of its frame.
        frame: u8,
        /// The players near it.
        players: Vec<Nearby>,
    },
    /// What a container with a loot table is filled with.
    FillLoot {
        /// The type of the cart or boat; `None` for a block.
        vehicle: Option<String>,
        /// Who opened it.
        opener: Option<Handle>,
        /// Its own table and seed, with the opener's luck.
        asked: ContainerChoice,
    },
}

/// A player near a beacon or conduit.
#[derive(Debug, Clone, Copy)]
pub struct Nearby {
    /// Who.
    pub player: Handle,
    /// Where the player's feet are.
    pub at: [f64; 3],
    /// Whether the player is in water or rain.
    pub wet: bool,
}

/// One effect for one player, as the plugin named it.
#[derive(Debug)]
pub struct Gift {
    /// Who.
    pub player: Handle,
    /// The name of the effect.
    pub effect: String,
    /// The level minus one.
    pub amplifier: u8,
    /// The ticks.
    pub duration: i32,
}

/// The answer, as the plugin gave it.
#[derive(Debug)]
pub enum Answer {
    /// To [`Question::Smelt`].
    Smelted(Option<Smelted>),
    /// To [`Question::Brew`].
    Brewed(Option<Brewed>),
    /// To [`Question::Offers`].
    Offers(Vec<Option<Offered>>),
    /// To [`Question::Smith`]: the result.
    Smithed(Option<Vec<u8>>),
    /// To [`Question::Forge`].
    Forged(Option<Reforged>),
    /// To [`Question::Craft`].
    Crafted(Option<CraftAnswer>),
    /// To [`Question::Grind`].
    Ground(Option<Reground>),
    /// To [`Question::Weave`]: the result.
    Woven(Option<Vec<u8>>),
    /// To [`Question::Chart`].
    Charted(Option<Charted>),
    /// To [`Question::Beacon`] and [`Question::Conduit`].
    Given(Vec<Gift>),
    /// To [`Question::FillLoot`]: what to fill with; `None` leaves the container.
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

impl State {
    /// The number of the plugin that holds `hook` of the block at `pos`: a station, or growth.
    pub(crate) fn station(&self, world: &str, pos: Pos, hook: BlockHook) -> Option<u16> {
        let chunks = self.chunks.get(world)?;
        let state = BlockView::state(chunks, pos)?;
        chunks.ticks.claimed.owner(state, hook)
    }

    /// Whether a plugin runs a station with a screen of slots at `pos`: a furnace, a stand or
    /// a table.
    pub(crate) fn claimed_station(&self, world: &str, pos: Pos) -> bool {
        use BlockHook::{Brew, Chart, Enchant, Forge, Grind, Smelt, Smith, Weave};
        [Smelt, Brew, Enchant, Smith, Forge, Grind, Weave, Chart]
            .into_iter()
            .any(|hook| self.station(world, pos, hook).is_some())
    }

    /// Asks the plugin of the number `owner` about a crafting grid of `world`, which is at no
    /// block. `None` when it failed.
    pub(crate) fn ask_crafting(
        &mut self,
        world: &str,
        owner: u16,
        question: Question,
    ) -> Option<Answer> {
        self.ask_station(world, Pos::from([0, 0, 0]), owner, question)
    }

    /// Asks the plugin of the number `owner` about the block at `pos`. `None` when it failed.
    pub(crate) fn ask_station(
        &mut self,
        world: &str,
        pos: Pos,
        owner: u16,
        question: Question,
    ) -> Option<Answer> {
        let at = packed::block(pos.into());
        match self.lend(world, owner, Ask::Station { at, question })? {
            Done::Station(answer) => Some(answer),
            Done::Hook
            | Done::Taken(_)
            | Done::Used(_)
            | Done::Hold(_)
            | Done::Wear(_)
            | Done::Dispense(_)
            | Done::Strike(_) => None,
        }
    }
}
