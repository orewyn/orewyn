//! What a claimed block asks of its plugin, and what the plugin answers.

use crate::kernel::claims::{
    Answer as StationAnswer, Answered, CartState, ClaimedCart, ClickAt, Doused, Footstep, HeldCall,
    KeepOut, Question, Strike, StrikeOutcome, WeatherColumn,
};
use orewyn_contracts::BlockHook;
use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::behaviour::{DispenseAnswer, Held};

/// What a claimed block asks of its plugin.
pub enum Ask {
    /// The answer to what the plugin asked in an earlier call.
    Answered(Answered),
    /// A block hook of the plugin.
    Hook {
        /// The hook.
        hook: BlockHook,
        /// Where the hook runs.
        starts: Vec<u64>,
    },
    /// Players and mobs on claimed blocks.
    Steps {
        /// `step-on` or `fall-on`.
        hook: BlockHook,
        /// Who is on which block.
        steps: Vec<Footstep>,
    },
    /// The columns of weather ticks of the plugin that holds them.
    Weather(Vec<WeatherColumn>),
    /// The minecarts of the plugin that moves them.
    Minecarts(Vec<ClaimedCart>),
    /// Burning bodies that claimed blocks put out.
    Douses(Vec<Doused>),
    /// A player uses a claimed block.
    Use {
        /// Where the block is.
        at: u64,
        /// The player.
        player: Handle,
        /// The slot of the hand, and whether it is the off hand.
        click: ClickAt,
        /// The item in the hand.
        item: String,
    },
    /// A dispenser uses an item on a claimed block.
    Dispense {
        /// Where the block is.
        at: u64,
        /// The way the dispenser faces.
        facing: u8,
        /// The item that it gives out.
        item: String,
    },
    /// An item goes into a claimed composter.
    Compost {
        /// Where the composter is.
        at: u64,
        /// The item.
        item: String,
    },
    /// A click on a block of a `held-use` claim.
    Hold(HeldCall),
    /// The holds that go on.
    Held(Vec<HeldCall>),
    /// The holds that ended.
    HeldEnds(Vec<HeldCall>),
    /// Bone meal reaches a claimed block, or a plugin asks for its tree.
    Grow {
        /// `bone-meal`, `grow-tree` or `lightning-strike`.
        hook: BlockHook,
        /// Where the block is.
        at: u64,
    },
    /// A block with the claim `build` is set.
    Build {
        /// Where it is set.
        at: u64,
        /// Its state.
        head: u32,
        /// Who set it; none for a dispenser.
        player: Option<Handle>,
        /// The blocks that the player may not change.
        keep_out: KeepOut,
    },
    /// A projectile hit a claimed block.
    Strike(Strike),
    /// A question of a station.
    Station {
        /// Where the block is.
        at: u64,
        /// The question.
        question: Question,
    },
}

/// What a plugin answers to an [`Ask`].
pub enum Done {
    /// The hook ran.
    Hook,
    /// Whether the plugin took the bone meal, the head or the item.
    Taken(bool),
    /// What the click costs, if the plugin took it.
    Used(Option<Held>),
    /// What the dispenser pays, if the plugin used the item.
    Dispense(Option<DispenseAnswer>),
    /// What the core does for a block that a projectile hit.
    Strike(StrikeOutcome),
    /// The answer of the station.
    Station(StationAnswer),
    /// The ticks that the plugin holds the item for.
    Hold(u32),
    /// The durability that each hold costs.
    Wear(Vec<u32>),
    /// The move of each minecart.
    Moves(Vec<CartState>),
}
