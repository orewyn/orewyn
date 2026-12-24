//! What a tree places with: the region, the random source, the tree's config and the sets of
//! blocks it has placed (`TreeFeature.place`).

use super::posset::PosSet;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::pos::Pos;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::WorldgenRandom;

/// Which of the tree's sets a write goes to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `rootSetter`.
    Root,
    /// `trunkSetter`.
    Trunk,
    /// `foliageSetter`.
    Foliage,
    /// `decorationSetter`.
    Decoration,
}

/// The block state providers a placement uses.
pub struct Providers {
    /// `trunk_provider`.
    pub trunk: StateProvider,
    /// `foliage_provider` (trees only).
    pub foliage: Option<StateProvider>,
    /// `below_trunk_provider` (trees only).
    pub below_trunk: Option<StateProvider>,
}

/// The state of one tree placement.
pub struct Placer<'a> {
    /// The blocks.
    pub region: &'a mut Region,
    /// The decoration random source.
    pub random: &'a mut WorldgenRandom,
    /// The data.
    pub lib: &'a Library,
    /// The block state providers.
    pub providers: &'a Providers,
    /// Root blocks.
    pub roots: PosSet,
    /// Trunk blocks.
    pub trunks: PosSet,
    /// Foliage blocks.
    pub foliage: PosSet,
    /// Decoration blocks.
    pub decorations: PosSet,
}

impl<'a> Placer<'a> {
    pub(super) fn new(ctx: &'a mut Ctx, providers: &'a Providers) -> Self {
        Self {
            region: &mut *ctx.region,
            random: &mut *ctx.random,
            lib: ctx.lib,
            providers,
            roots: PosSet::default(),
            trunks: PosSet::default(),
            foliage: PosSet::default(),
            decorations: PosSet::default(),
        }
    }

    /// `setBlock(pos, state, 19)` and the record of the position.
    pub fn put(&mut self, kind: Kind, pos: Pos, state: State) {
        match kind {
            Kind::Root => self.roots.insert(pos),
            Kind::Trunk => self.trunks.insert(pos),
            Kind::Foliage => self.foliage.insert(pos),
            Kind::Decoration => self.decorations.insert(pos),
        }
        self.region.set(pos[0], pos[1], pos[2], state);
    }

    /// The state at a position.
    #[must_use]
    pub fn get(&self, pos: Pos) -> State {
        self.region.get(pos[0], pos[1], pos[2])
    }

    /// Whether the block at a position is in a block tag.
    #[must_use]
    pub fn in_tag(&self, pos: Pos, tag: &str) -> bool {
        let shared = &self.region.shared;
        shared
            .blocks
            .contains(tag, shared.registry.name(self.get(pos)))
    }

    /// Whether the block at a position is air.
    #[must_use]
    pub fn is_air(&self, pos: Pos) -> bool {
        self.region.is_air(pos[0], pos[1], pos[2])
    }

    /// `state.is(block)` at a position.
    #[must_use]
    pub fn is_block(&self, pos: Pos, name: &str) -> bool {
        self.region.shared.registry.name(self.get(pos)) == name
    }

    /// `TreeFeature.validTreePos`.
    #[must_use]
    pub fn valid_tree_pos(&self, pos: Pos) -> bool {
        self.is_air(pos) || self.in_tag(pos, "replaceable_by_trees")
    }

    /// `TreeFeature.isAirOrLeaves`.
    #[must_use]
    pub fn is_air_or_leaves(&self, pos: Pos) -> bool {
        self.is_air(pos) || self.in_tag(pos, "leaves")
    }

    /// Whether the position holds a water source (`isSourceOfType(WATER)`).
    #[must_use]
    pub fn is_water_source(&self, pos: Pos) -> bool {
        let reg = &self.region.shared.registry;
        let s = self.get(pos);
        reg.has(s, flag::FLUID) && !reg.has(s, flag::LAVA) && reg.has(s, flag::FLUID_SOURCE)
    }

    /// Whether the position holds water of any kind (`FluidTags.WATER`).
    #[must_use]
    pub fn is_water(&self, pos: Pos) -> bool {
        let reg = &self.region.shared.registry;
        let s = self.get(pos);
        reg.has(s, flag::FLUID) && !reg.has(s, flag::LAVA)
    }

    /// The state with a property changed; unchanged when the block lacks it (`trySetValue`).
    #[must_use]
    pub fn with(&self, state: State, property: &str, value: &str) -> State {
        self.region.shared.registry.with(state, property, value)
    }

    /// The state with `waterlogged` set from the fluid at a position, if the block has it.
    #[must_use]
    pub fn waterlogged(&self, state: State, pos: Pos, source_only: bool) -> State {
        if !self
            .region
            .shared
            .registry
            .has_property(state, "waterlogged")
        {
            return state;
        }
        let water = if source_only {
            self.is_water_source(pos)
        } else {
            self.is_water(pos)
        };
        self.with(state, "waterlogged", if water { "true" } else { "false" })
    }
}
