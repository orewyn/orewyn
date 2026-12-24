//! The worlds that an instance starts with.

use std::collections::BTreeSet;

/// A world as the edge needs it: the dimension name and the spawn point.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorldInfo {
    /// The world ID, `namespace:name`. It is the dimension name that the client sees.
    pub id: String,
    /// Where a player appears.
    pub spawn: (f64, f64, f64),
}

/// The worlds that an instance starts with.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldSet {
    /// The world players join.
    pub default: String,
    /// The most worlds, persistent and temporary.
    pub max: usize,
    /// The persistent worlds, in world-ID order.
    pub worlds: Vec<WorldInfo>,
    /// The IDs of the hardcore worlds.
    pub hardcore: BTreeSet<String>,
}

impl Default for WorldSet {
    /// One world, `orewyn:world`, at the spawn point of 0.0.1.
    fn default() -> Self {
        Self {
            default: "orewyn:world".to_owned(),
            max: 64,
            worlds: vec![WorldInfo {
                id: "orewyn:world".to_owned(),
                spawn: (0.5, 64.0, 0.5),
            }],
            hardcore: BTreeSet::new(),
        }
    }
}

impl WorldSet {
    /// The world with this ID.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&WorldInfo> {
        self.worlds.iter().find(|w| w.id == id)
    }

    /// The default world.
    #[must_use]
    pub fn default_world(&self) -> Option<&WorldInfo> {
        self.get(&self.default)
    }
}
