//! A coded piece being placed in one chunk, with blocks by name: what a `postProcess` of
//! vanilla reads like.

use loam_world::Compound;

use super::{BlockSelector, BoxSpec, Ctx, Frame, Pos, Site, State};
use crate::worldgen::features::flag;

/// Writes the blocks of one piece in one chunk. Positions are local to the piece.
pub struct Painter<'a, 'c> {
    /// The frame of the piece.
    pub frame: &'a Frame,
    /// What the piece is placed with.
    pub ctx: &'a mut Ctx<'c>,
    /// The chunk.
    pub site: &'a Site,
}

impl Painter<'_, '_> {
    /// The state of `block`, such as `lever[facing=north,face=wall]`, without its namespace.
    #[must_use]
    pub fn state(&self, block: &str) -> State {
        let registry = &self.ctx.region.shared.registry;
        registry
            .parse(&format!("minecraft:{block}"))
            .unwrap_or_default()
    }

    /// `placeBlock`.
    pub fn set(&mut self, at: Pos, block: &str) {
        let state = self.state(block);
        self.frame.place(self.ctx, self.site, state, at);
    }

    /// `placeBlock` at each of `at`.
    pub fn sets(&mut self, block: &str, at: &[Pos]) {
        let state = self.state(block);
        for &at in at {
            self.frame.place(self.ctx, self.site, state, at);
        }
    }

    /// `generateBox` of one block.
    pub fn fill(&mut self, from: Pos, to: Pos, block: &str) {
        self.hollow(from, to, block, block);
    }

    /// `generateBox`: `edge` on the surface and `inside` within.
    pub fn hollow(&mut self, from: Pos, to: Pos, edge: &str, inside: &str) {
        let states = (self.state(edge), self.state(inside));
        let spec = BoxSpec(from, to);
        self.frame
            .fill_box(self.ctx, self.site, spec, states, false);
    }

    /// `generateBox` of one block that leaves air alone.
    pub fn refill(&mut self, from: Pos, to: Pos, block: &str) {
        let state = self.state(block);
        let spec = BoxSpec(from, to);
        self.frame
            .fill_box(self.ctx, self.site, spec, (state, state), true);
    }

    /// `generateAirBox`.
    pub fn air(&mut self, from: Pos, to: Pos) {
        self.frame.air_box(self.ctx, self.site, BoxSpec(from, to));
    }

    /// `generateBox` with a selector.
    pub fn select(&mut self, from: Pos, to: Pos, selector: &mut dyn BlockSelector) {
        let spec = BoxSpec(from, to);
        self.frame
            .select_box(self.ctx, self.site, spec, selector, false);
    }

    /// `fillColumnDown`.
    pub fn column(&mut self, at: Pos, block: &str) {
        let state = self.state(block);
        self.frame.fill_column_down(self.ctx, self.site, state, at);
    }

    /// `createChest`: a chest that turns its back to the wall, with a loot table and a seed
    /// drawn from the decoration random source. `false` outside the chunk or on a chest.
    pub fn chest(&mut self, at: Pos, table: &str) -> bool {
        let at = self.frame.world(at);
        if !self.site.chunk_box.contains(at) || self.is(at, "minecraft:chest") {
            return false;
        }
        let chest = self.reorient(at);
        self.ctx.region.set(at[0], at[1], at[2], chest);
        self.loot(at, table);
        true
    }

    /// `createDispenser`.
    pub fn dispenser(&mut self, at: Pos, facing: &str, table: &str) -> bool {
        let world = self.frame.world(at);
        if !self.site.chunk_box.contains(world) || self.is(world, "minecraft:dispenser") {
            return false;
        }
        self.set(at, &format!("dispenser[facing={facing}]"));
        self.loot(world, table);
        true
    }

    /// Gives the container at the world position `at` the loot table `table`.
    fn loot(&mut self, at: Pos, table: &str) {
        let seed = crate::worldgen::random::RandomSource::next_long(self.ctx.random);
        self.ctx.region.set_loot(at, table, seed);
    }

    fn is(&self, [x, y, z]: Pos, block: &str) -> bool {
        let state = self.ctx.region.get(x, y, z);
        self.ctx.region.shared.registry.name(state) == block
    }

    /// `StructurePiece.reorient` of a new chest at the world position `at`.
    fn reorient(&self, at: Pos) -> State {
        // North, east, south and west, each with its opposite two further on.
        const SIDES: [([i32; 2], &str); 4] = [
            ([0, -1], "north"),
            ([1, 0], "east"),
            ([0, 1], "south"),
            ([-1, 0], "west"),
        ];
        let registry = &self.ctx.region.shared.registry;
        let chest = self.state("chest");
        let beside = |side: usize| {
            let [dx, dz] = SIDES[side % 4].0;
            self.ctx.region.get(at[0] + dx, at[1], at[2] + dz)
        };
        let solid = |side| registry.has(beside(side), flag::SOLID_RENDER);
        let facing = |side: usize| registry.with(chest, "facing", SIDES[side % 4].1);
        let mut wall = None;
        for side in 0..4 {
            if registry.name(beside(side)) == "minecraft:chest" {
                return chest;
            }
            if solid(side) {
                if wall.is_some() {
                    wall = None;
                    break;
                }
                wall = Some(side);
            }
        }
        if let Some(wall) = wall {
            return facing(wall + 2);
        }
        // A new chest faces north.
        let mut lock = 0;
        if solid(lock) {
            lock += 2;
        }
        if solid(lock) {
            lock += 1;
        }
        if solid(lock) {
            lock += 2;
        }
        facing(lock)
    }

    /// The block entity data of the block at the world position `at`, for a kind to fill.
    pub fn block_entity(&mut self, [x, y, z]: Pos) -> Option<&mut Compound> {
        self.ctx.region.block_entity_mut(x, y, z)
    }
}
