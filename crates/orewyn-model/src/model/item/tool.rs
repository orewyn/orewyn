//! What a tool does to blocks.

use serde::{Deserialize, Serialize};

/// A rule of a tool: how it mines some blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolRule {
    /// The blocks, with tags expanded.
    pub blocks: std::collections::BTreeSet<String>,
    /// The mining speed, if this rule sets one.
    pub speed: Option<f32>,
    /// Whether the tool harvests these blocks, if this rule says.
    pub correct: Option<bool>,
}

/// The `tool` component of an item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    /// The rules; the first that matches and sets a value wins.
    pub rules: Vec<ToolRule>,
    /// The speed where no rule sets one.
    pub default_speed: f32,
    /// The damage that breaking one block costs.
    pub damage_per_block: u32,
    /// Whether a creative player breaks blocks while they hold it.
    pub breaks_in_creative: bool,
}

impl Tool {
    /// The speed against a block, and whether the tool is correct for its drops.
    #[must_use]
    pub fn against(&self, block: &str) -> (f32, bool) {
        let matching = || self.rules.iter().filter(|r| r.blocks.contains(block));
        (
            matching()
                .find_map(|r| r.speed)
                .unwrap_or(self.default_speed),
            matching().find_map(|r| r.correct).unwrap_or(false),
        )
    }
}
