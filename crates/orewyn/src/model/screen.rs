//! What the events of a container screen carry, beside clicks.

use serde::{Deserialize, Serialize};

use crate::model::item::SlotClick;

/// A container screen of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct OpenedContainer {
    /// The window.
    pub window: i32,
    /// The block that was used.
    pub block: [i32; 3],
}

/// A click that takes what a crafting grid or a station made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct ContainerCraft {
    /// The click.
    pub click: SlotClick,
    /// The item that is made, such as `minecraft:chest`.
    pub item: String,
    /// How many one craft makes.
    pub count: u8,
}

/// The end of a drag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct ContainerDrag {
    /// The click that ends it.
    pub click: SlotClick,
    /// The slots that were dragged over, in order.
    pub slots: Vec<i16>,
}
