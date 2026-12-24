//! The advancement screen of a client, as neutral data.

use super::AdvancementCriteria;

/// The frame around an icon, which also names the toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum AdvancementFrame {
    /// A normal advancement.
    #[default]
    Task,
    /// A challenge.
    Challenge,
    /// A goal.
    Goal,
}

/// How a client shows an advancement.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AdvancementDisplay {
    /// The title, as the JSON of a text component.
    pub title: serde_json::Value,
    /// The description, as the JSON of a text component.
    pub description: serde_json::Value,
    /// The item ID and count of the icon.
    pub icon: (i32, u8),
    /// The frame.
    pub frame: AdvancementFrame,
    /// The tab background, on roots.
    pub background: Option<String>,
    /// Whether completing it shows a toast.
    pub show_toast: bool,
    /// Whether it stays unseen until done.
    pub hidden: bool,
}

/// An advancement the client has not heard of.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AdvancementNode {
    /// `namespace:path`.
    pub id: String,
    /// The advancement above it.
    pub parent: Option<String>,
    /// How it is shown.
    pub display: Option<AdvancementDisplay>,
    /// Groups of criterion names; each group needs one.
    pub requirements: Vec<Vec<String>>,
    /// Where the client draws it.
    pub position: (f32, f32),
}

/// One change of a client's advancement screen.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AdvancementScreen {
    /// Whether the client forgets what it had.
    pub reset: bool,
    /// Advancements that became visible.
    pub added: Vec<AdvancementNode>,
    /// Advancements that stopped being visible.
    pub removed: Vec<String>,
    /// Progress that changed.
    pub progress: Vec<AdvancementCriteria>,
}

/// What the edge is asked to show of advancements.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum AdvancementCommand {
    /// Change the advancement screen.
    Screen(AdvancementScreen),
    /// Tell of an advancement in the chat: the JSON of a text component.
    Announce(serde_json::Value),
}

/// A stack as advancements look at it: the item's name and the count.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeedItem {
    /// `minecraft:stick`.
    pub name: String,
    /// How many.
    pub count: u8,
}

/// A block as advancements look at it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeedBlock {
    /// `minecraft:oak_door`.
    pub name: String,
    /// The properties of its state.
    pub state: Vec<(String, String)>,
}

/// A place: a position, its biome's ID and its dimension type.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Whereabouts {
    /// Where.
    pub position: [f64; 3],
    /// The ID in the biome registry, when the chunk is loaded.
    pub biome: Option<u32>,
    /// `minecraft:the_nether`.
    pub dimension: String,
}

/// The player who did something.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Doer {
    /// Where the player is.
    pub at: Whereabouts,
    /// The stacks in the main hand, off hand, head, chest, legs and feet.
    pub equipment: [Option<DeedItem>; 6],
}

/// How a block was used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BlockDeed {
    /// The player placed it.
    Placed,
    /// The player used an item on it.
    ItemUsedOn,
    /// The player used it, with an item or without.
    Used,
    /// The player used it, not using the item.
    UsedWithoutItem,
}

/// Something that a player did or that happened to them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Deed {
    /// One second online: vanilla's `tick` and `location`.
    Second,
    /// A stack of the inventory changed.
    Inventory {
        /// The stack that is new in its slot.
        changed: DeedItem,
        /// Every stack.
        items: Vec<DeedItem>,
        /// The occupied, full and empty slots.
        slots: [u32; 3],
    },
    /// A block was placed or used.
    Block {
        /// How.
        how: BlockDeed,
        /// The block.
        block: DeedBlock,
        /// The centre of the block.
        at: Whereabouts,
        /// The stack in the main hand.
        tool: Option<DeedItem>,
    },
    /// The player moved into a block.
    Entered(DeedBlock),
    /// The player changed dimension.
    ChangedDimension {
        /// The dimension type it left.
        from: String,
        /// The one it is in now.
        to: String,
    },
    /// The player came back to the overworld from the nether.
    NetherTravel {
        /// Where in the overworld it left.
        start: Whereabouts,
    },
    /// The player hit another player, or another player hit them.
    Hit {
        /// Whether the player struck the blow.
        struck: bool,
        /// The damage before armour and effects.
        dealt: f32,
        /// What it cost in health and absorption.
        taken: f32,
    },
    /// A bucket was filled.
    FilledBucket(DeedItem),
    /// A tool wore.
    Durability {
        /// The tool.
        item: DeedItem,
        /// The durability left.
        left: u32,
        /// The change, negative for wear.
        delta: i32,
    },
    /// A container filled itself from a loot table as the player opened it.
    ContainerLoot(String),
    /// The player crafted the recipe.
    Crafted(String),
    /// The player unlocked the recipe.
    Unlocked(String),
    /// The player lay down in a bed.
    SleptInBed,
}

/// What a completed advancement gives.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Earned {
    /// The text component that tells everyone, if the advancement is announced.
    pub announcement: Option<Announcement>,
    /// Experience points.
    pub experience: u32,
    /// Recipes to unlock.
    pub recipes: Vec<String>,
}

/// The chat message of a completed advancement.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Announcement {
    /// The frame, which picks the message.
    pub frame: AdvancementFrame,
    /// The title, as the JSON of a text component.
    pub title: serde_json::Value,
    /// The description, shown on hover.
    pub description: serde_json::Value,
}

/// The advancements of one player.
pub trait PlayerAdvancements: Send {
    /// Checks a deed against the criteria, and gives what it completed.
    fn happen(&mut self, doer: &Doer, deed: &Deed) -> Vec<Earned>;

    /// The changes of the screen since the last call.
    fn screen(&mut self) -> Option<AdvancementScreen>;

    /// Keeps the progress.
    ///
    /// # Errors
    ///
    /// The data cannot be written.
    fn save(&self) -> Result<(), String>;
}

/// The advancements of an instance.
pub trait Advancements: Send + Sync {
    /// The progress of a player who joins. `None` when it cannot be read.
    fn join(&self, player: uuid::Uuid) -> Option<Box<dyn PlayerAdvancements>>;
}
