//! A block state, as the generator sees it.

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, PoisonError};

/// Every state text seen so far, each kept once for the life of the process. The data
/// bounds it: a data set names a limited number of block states.
static STATES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

/// The two states that the fill asks for block by block, so that they take no lock.
static AIR: &str = "minecraft:air";
static LAVA: &str = "minecraft:lava";

fn intern(state: &str) -> &'static str {
    if state == AIR {
        return AIR;
    }
    if state == LAVA {
        return LAVA;
    }
    let mut states = STATES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = states.get(state) {
        return known;
    }
    let text: &'static str = Box::leak(state.into());
    states.insert(text);
    text
}

/// A block state by its text form, such as `minecraft:stone` or
/// `minecraft:deepslate[axis=y]`. Equal states compare equal, as vanilla's canonical
/// `BlockState` objects do. It is one interned reference, so that copying it, comparing it
/// and asking for air cost nothing and allocate nothing.
// ponytail: an interned string, not the registry's block state ID. Upgrade path: hold the
// ID once the provider maps states to registry IDs.
#[derive(Clone, Copy, Debug)]
pub struct Block(&'static str);

impl PartialEq for Block {
    fn eq(&self, other: &Self) -> bool {
        // Interned: equal text is the same reference.
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Block {}

impl Hash for Block {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl Block {
    /// The block state with this text form.
    #[must_use]
    pub fn new(state: &str) -> Self {
        Self(intern(state))
    }

    /// `minecraft:air`.
    #[must_use]
    pub fn air() -> Self {
        Self(AIR)
    }

    /// `minecraft:lava`.
    #[must_use]
    pub fn lava() -> Self {
        Self(LAVA)
    }

    /// The text form.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        self.0
    }

    /// Whether this is air (vanilla's `isAir`, for the three air blocks).
    #[must_use]
    pub fn is_air(&self) -> bool {
        matches!(
            self.0,
            "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
        )
    }

    /// Whether the block, ignoring properties, is `name` (vanilla's `is(Block)`).
    #[must_use]
    pub fn is(&self, name: &str) -> bool {
        self.0.split('[').next() == Some(name)
    }
}

#[cfg(test)]
mod tests {
    use super::Block;

    #[test]
    fn equal_text_is_one_state_however_it_is_made() {
        let built = format!("minecraft:{}", "stone");
        assert_eq!(Block::new(&built), Block::new("minecraft:stone"));
        assert_eq!(Block::new("minecraft:air"), Block::air());
        assert_eq!(Block::new("minecraft:lava"), Block::lava());
        assert_ne!(Block::air(), Block::lava());
        assert_eq!(Block::new(&built).as_str(), "minecraft:stone");
    }
}
