//! What the rules read of the running world.

use crate::vanilla::worldgen::features::{Level, State, StateRegistry, Tags, flag};
use orewyn_shared::world::behaviour::{BlockView, Effect, Pos, Side, Sound, Vary};

use crate::vanilla::blocks::data::Data;

/// The data and a view of the world.
#[derive(Clone, Copy)]
pub(crate) struct World<'a> {
    pub data: &'a Data,
    pub view: &'a dyn BlockView,
}

impl Level for World<'_> {
    fn at(&self, pos: [i32; 3]) -> State {
        self.get(pos)
    }

    fn states(&self) -> &StateRegistry {
        &self.data.states
    }

    fn block_tags(&self) -> &Tags {
        &self.data.blocks
    }

    fn fluid_tags(&self) -> &Tags {
        &self.data.fluids
    }
}

impl World<'_> {
    /// Whether the biome at a position makes fire burn out faster.
    pub fn humid(&self, pos: Pos) -> bool {
        let id = self.view.biome(pos).map(|id| id as usize);
        id.is_some_and(|id| self.data.humid.get(id) == Some(&true))
    }

    /// The state at a position; air where nothing is loaded.
    pub fn get(&self, pos: Pos) -> State {
        self.view.state(pos).unwrap_or(self.data.air)
    }

    pub fn name(&self, state: State) -> &str {
        self.data.states.name(state)
    }

    /// Whether the block of a state is of the Java class.
    pub fn is(&self, state: State, class: &str) -> bool {
        self.data.states.is_class(state, class)
    }

    /// The value of a property, or an empty string.
    pub fn prop(&self, state: State, key: &str) -> &str {
        self.data.states.get(state, key).unwrap_or("")
    }

    /// The state with one property changed.
    pub fn with(&self, state: State, key: &str, value: &str) -> State {
        self.data.states.with(state, key, value)
    }

    pub fn flag(&self, state: State, flag: u64) -> bool {
        self.data.states.has(state, flag)
    }

    pub fn tagged(&self, state: State, tag: &str) -> bool {
        self.data.blocks.contains(tag, self.name(state))
    }

    /// The state of the block named `block` with every property of `state` that it has too;
    /// `None` if there is no such block.
    pub fn like(&self, state: State, block: &str) -> Option<State> {
        let other = self.data.states.default_state(block)?;
        let text = self.data.states.text(state);
        let Some((_, properties)) = text.split_once('[') else {
            return Some(other);
        };
        let properties = properties.trim_end_matches(']').split(',');
        Some(
            properties
                .filter_map(|p| p.split_once('='))
                .fold(other, |s, (k, v)| self.with(s, k, v)),
        )
    }

    /// The state with its `open` property turned over.
    pub fn toggled(&self, state: State) -> State {
        self.with_bool(state, "open", self.prop(state, "open") != "true")
    }

    /// The state with a `true` or `false` property set.
    pub fn with_bool(&self, state: State, key: &str, on: bool) -> State {
        self.with(state, key, if on { "true" } else { "false" })
    }

    /// The sound of `key` at full volume and pitch.
    pub fn sound(&self, key: &str) -> Option<Sound> {
        self.data.sounds.named(key, 1.0, (1.0, Vary::No))
    }

    /// The effect of that sound at `pos`, if there is one.
    pub fn heard(&self, pos: Pos, key: &str) -> Vec<(Pos, Effect)> {
        let sound = self.sound(key).map(|s| (pos, Effect::Sound(s)));
        sound.into_iter().collect()
    }

    /// Whether two states are of the same block.
    pub fn same_block(&self, a: State, b: State) -> bool {
        self.data.states.block_index(a) == self.data.states.block_index(b)
    }

    /// Whether the face of a state on `side` is sturdy.
    pub fn sturdy(&self, state: State, side: Side) -> bool {
        self.flag(state, 1 << (flag::STURDY_SHIFT + dir_index(side)))
    }

    /// Whether the face of a state on `side` supports the middle of a block.
    pub fn center_sturdy(&self, state: State, side: Side) -> bool {
        self.flag(state, 1 << (flag::CENTER_SHIFT + dir_index(side)))
    }

    /// Whether the top of the block below `pos` holds a rail.
    pub fn rigid_below(&self, pos: Pos) -> bool {
        let below = self.get(Side::Down.from(pos));
        self.flag(below, 1 << (flag::RIGID_SHIFT + dir_index(Side::Up)))
    }

    /// Whether the block next to `pos` on `side` gives a sturdy face toward `pos`.
    pub fn sturdy_at(&self, pos: Pos, side: Side) -> bool {
        self.sturdy(self.get(side.from(pos)), side.opposite())
    }

    /// Whether the block at `pos` is a water source.
    pub fn water_source(&self, pos: Pos) -> bool {
        let s = self.get(pos);
        self.flag(s, flag::FLUID_SOURCE) && !self.flag(s, flag::LAVA)
    }
}

/// The order of the flags in the report.
const fn dir_index(side: Side) -> u32 {
    match side {
        Side::Down => 0,
        Side::Up => 1,
        Side::North => 2,
        Side::South => 3,
        Side::West => 4,
        Side::East => 5,
    }
}
