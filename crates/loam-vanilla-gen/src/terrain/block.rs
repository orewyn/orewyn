//! A block state, as the generator sees it.

use std::sync::Arc;

/// A block state by its text form, such as `minecraft:stone` or
/// `minecraft:deepslate[axis=y]`. Equal states compare equal, as vanilla's canonical
/// `BlockState` objects do.
// ponytail: a string compare. Upgrade path: intern to a small integer once the provider
// maps states to registry IDs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Block(Arc<str>);

impl Block {
    /// The block state with this text form.
    #[must_use]
    pub fn new(state: &str) -> Self {
        Self(Arc::from(state))
    }

    /// `minecraft:air`.
    #[must_use]
    pub fn air() -> Self {
        Self::new("minecraft:air")
    }

    /// The text form.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether this is air (vanilla's `isAir`, for the three air blocks).
    #[must_use]
    pub fn is_air(&self) -> bool {
        matches!(
            &*self.0,
            "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
        )
    }

    /// Whether the block, ignoring properties, is `name` (vanilla's `is(Block)`).
    #[must_use]
    pub fn is(&self, name: &str) -> bool {
        self.0.split('[').next() == Some(name)
    }
}
