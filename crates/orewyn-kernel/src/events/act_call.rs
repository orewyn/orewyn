//! What the events of a player's other acts carry, and what a click shows of the world.

use orewyn_shared::world::behaviour::Pos;

use orewyn_contracts::contracts::Handle;

/// Why experience changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExperienceCause {
    /// An experience orb was picked up.
    Orb,
    /// An advancement rewards it.
    Advancement,
    /// A plugin gives it.
    Plugin,
    /// An enchanting table takes it.
    Enchanting,
    /// An anvil takes it.
    Anvil,
    /// The `experience` command gives or takes it.
    Command,
}

/// What a player is about to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerAct {
    /// `orewyn:player/step-on-block`.
    StepOn {
        /// The block.
        block: Pos,
        /// Its ID.
        kind: String,
    },
    /// `orewyn:player/edit-sign`.
    EditSign {
        /// The sign.
        block: Pos,
        /// Whether it is the front.
        front: bool,
        /// What was typed.
        lines: Vec<String>,
    },
    /// `orewyn:player/rename-item`.
    RenameItem {
        /// The anvil.
        block: Pos,
        /// What was typed.
        name: String,
    },
    /// `orewyn:player/edit-book`.
    EditBook {
        /// The hotbar slot, 0 to 8, or 40 for the off hand.
        slot: u8,
        /// The pages.
        pages: Vec<String>,
        /// Set when the book is signed.
        title: Option<String>,
    },
    /// `orewyn:player/take-lectern-book`.
    TakeLecternBook {
        /// The lectern.
        block: Pos,
        /// The book's ID.
        item: String,
    },
    /// `orewyn:player/enchant-item`.
    Enchant {
        /// The table.
        block: Pos,
        /// The item's ID.
        item: String,
        /// The offer, 0 to 2.
        button: u8,
        /// The level that the offer asks for.
        level: u32,
        /// The levels that the press takes.
        cost: u32,
    },
    /// `orewyn:player/experience`.
    Experience {
        /// Positive is a gain.
        amount: i64,
        /// Whether `amount` counts levels, not points.
        levels: bool,
        /// Why.
        cause: ExperienceCause,
    },
    /// `orewyn:player/creative-text`.
    CreativeText {
        /// The item's ID.
        item: String,
        /// The texts on the stack.
        texts: Vec<String>,
        /// Whether the client drops the stack rather than puts it into a slot.
        dropped: bool,
    },
}

impl PlayerAct {
    /// The event that plugins subscribe to.
    pub(crate) const fn event(&self) -> &'static str {
        match self {
            Self::StepOn { .. } => "orewyn:player/step-on-block",
            Self::EditSign { .. } => "orewyn:player/edit-sign",
            Self::EditBook { .. } => "orewyn:player/edit-book",
            Self::RenameItem { .. } => "orewyn:player/rename-item",
            Self::TakeLecternBook { .. } => "orewyn:player/take-lectern-book",
            Self::Enchant { .. } => "orewyn:player/enchant-item",
            Self::Experience { .. } => "orewyn:player/experience",
            Self::CreativeText { .. } => "orewyn:player/creative-text",
        }
    }
}

/// What one of these events carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActCall {
    /// Who acts.
    pub player: Handle,
    /// What it does.
    pub act: PlayerAct,
    /// Which of the things that the kernel holds back this is.
    pub(crate) ticket: u64,
}

/// What the server knows of a click beyond the client's packet.
#[derive(Debug, Clone, PartialEq)]
pub struct ClickFacts {
    /// The ID of the item in the clicking hand.
    pub item: Option<String>,
    /// The ID of the clicked block.
    pub block: Option<String>,
    /// Where on the block the player looks; only for a dig.
    pub point: Option<[f64; 3]>,
    /// A `use-item` that is the rest of a click on a block or an entity.
    pub after_click: bool,
}

// The point is finite.
impl Eq for ClickFacts {}
