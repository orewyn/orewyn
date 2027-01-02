//! The advancement screen of a client, as neutral data.

use super::AdvancementCriteria;

mod deed;

pub use deed::{
    BlockDeed, Deed, DeedBlock, DeedBlow, DeedEntity, DeedItem, DeedVehicle, Doer, Handover,
    ToldDeed, Whereabouts,
};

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
