//! What a claimed station block asks its plugin, and what the plugin answers. Items cross
//! packed, and the kernel reads them.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::packed;

use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;
use crate::plugin::BlockHook;
use crate::plugin::contracts::Handle;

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
    /// To [`Question::Beacon`] and [`Question::Conduit`].
    Given(Vec<Gift>),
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
    /// The number of the plugin that holds the station hook of the block at `pos`.
    pub(crate) fn station(&self, world: &str, pos: Pos, hook: BlockHook) -> Option<u16> {
        let chunks = self.chunks.get(world)?;
        let state = BlockView::state(chunks, pos)?;
        chunks.ticks.claimed.owner(state, hook)
    }

    /// Whether a plugin runs a station with a screen of slots at `pos`: a furnace, a stand or
    /// a table.
    pub(crate) fn claimed_station(&self, world: &str, pos: Pos) -> bool {
        [BlockHook::Smelt, BlockHook::Brew, BlockHook::Enchant]
            .into_iter()
            .any(|hook| self.station(world, pos, hook).is_some())
    }

    /// Asks the plugin of the number `owner` about the block at `pos`. `None` when it failed.
    pub(crate) fn ask_station(
        &mut self,
        world: &str,
        pos: Pos,
        owner: u16,
        question: Question,
    ) -> Option<Answer> {
        let at = packed::block(pos);
        match self.lend(world, owner, Ask::Station { at, question })? {
            Done::Station(answer) => Some(answer),
            Done::Hook | Done::Use(_) => None,
        }
    }
}
