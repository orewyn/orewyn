//! A block state, as the generator sees it.

use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, PoisonError};

/// What the generator asks about a state, read from its text once. The fill asks for these
/// for every block, so none of them may scan the text.
#[derive(Debug)]
struct State {
    text: &'static str,
    /// The text without its properties.
    name: &'static str,
    air: bool,
    fluid: bool,
    liquid: Option<Liquid>,
}

/// What a state is when it is nothing but a fluid.
#[derive(Debug, PartialEq, Eq)]
enum Liquid {
    Water,
    Lava,
}

impl State {
    fn read(text: &'static str) -> Self {
        let name = text.split_once('[').map_or(text, |(name, _)| name);
        Self {
            text,
            name,
            air: matches!(
                name,
                "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
            ),
            fluid: matches!(name, "minecraft:water" | "minecraft:lava")
                || text.contains("waterlogged=true"),
            liquid: match name {
                "minecraft:water" => Some(Liquid::Water),
                "minecraft:lava" => Some(Liquid::Lava),
                _ => None,
            },
        }
    }
}

/// Every state seen so far, each kept once for the life of the process. The data bounds
/// it: a data set names a limited number of block states.
static STATES: Mutex<BTreeMap<&'static str, &'static State>> = Mutex::new(BTreeMap::new());

/// The two states that the fill asks for block by block, so that they take no lock.
static AIR: State = State {
    text: "minecraft:air",
    name: "minecraft:air",
    air: true,
    fluid: false,
    liquid: None,
};
static LAVA: State = State {
    text: "minecraft:lava",
    name: "minecraft:lava",
    air: false,
    fluid: true,
    liquid: Some(Liquid::Lava),
};

fn intern(text: &str) -> &'static State {
    if text == AIR.text {
        return &AIR;
    }
    if text == LAVA.text {
        return &LAVA;
    }
    let mut states = STATES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = states.get(text) {
        return known;
    }
    let text: &'static str = Box::leak(text.into());
    let state: &'static State = Box::leak(Box::new(State::read(text)));
    states.insert(text, state);
    state
}

/// A block state by its text form, such as `minecraft:stone` or
/// `minecraft:deepslate[axis=y]`. Equal states compare equal, as vanilla's canonical
/// `BlockState` objects do. It is one interned reference, so that copying it, comparing it
/// and asking what it is cost nothing and allocate nothing.
// ponytail: an interned state, not the registry's block state ID. Upgrade path: hold the
// ID once the provider maps states to registry IDs.
#[derive(Clone, Copy, Debug)]
pub struct Block(&'static State);

impl PartialEq for Block {
    fn eq(&self, other: &Self) -> bool {
        // Interned: equal text is the same reference.
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Block {}

impl Hash for Block {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.text.hash(state);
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
        Self(&AIR)
    }

    /// `minecraft:lava`.
    #[must_use]
    pub fn lava() -> Self {
        Self(&LAVA)
    }

    /// The text form.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        self.0.text
    }

    /// Whether this is air (vanilla's `isAir`, for the three air blocks).
    #[must_use]
    pub fn is_air(&self) -> bool {
        self.0.air
    }

    /// Whether the block holds a fluid (vanilla's `!getFluidState().isEmpty()`).
    #[must_use]
    pub fn has_fluid(&self) -> bool {
        self.0.fluid
    }

    /// Whether the block is water, ignoring properties.
    #[must_use]
    pub fn is_water(&self) -> bool {
        self.0.liquid == Some(Liquid::Water)
    }

    /// Whether the block is lava, ignoring properties.
    #[must_use]
    pub fn is_lava(&self) -> bool {
        self.0.liquid == Some(Liquid::Lava)
    }

    /// Whether the block, ignoring properties, is `name` (vanilla's `is(Block)`).
    #[must_use]
    pub fn is(&self, name: &str) -> bool {
        self.0.name == name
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

    #[test]
    fn what_a_state_is_follows_from_its_text() {
        assert!(Block::new("minecraft:cave_air").is_air());
        assert!(Block::new("minecraft:water[level=0]").has_fluid());
        assert!(Block::new("minecraft:oak_stairs[waterlogged=true]").has_fluid());
        assert!(!Block::new("minecraft:oak_stairs[waterlogged=false]").has_fluid());
        assert!(Block::new("minecraft:deepslate[axis=y]").is("minecraft:deepslate"));
        assert!(!Block::new("minecraft:deepslate[axis=y]").is("minecraft:deep"));
    }
}
