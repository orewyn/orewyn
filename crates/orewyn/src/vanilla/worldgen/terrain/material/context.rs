//! `MaterialRuleContext`: the position that rules evaluate, and counters that tell lazy
//! conditions when to recompute.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use super::env::SurfaceEnv;
use crate::vanilla::worldgen::volume::Volume;

mod surface;

/// The state shared by the rules of one chunk.
///
/// Two counters count updates: `update_xz` bumps both, `update_y` bumps the Y counter
/// only. A lazy condition remembers the counter it last computed at.
#[derive(Debug, Default)]
pub struct MaterialContext {
    xz_counter: Cell<u64>,
    y_counter: Cell<u64>,
    block_x: i32,
    block_z: i32,
    block_y: i32,
    surface_gradient_x: i32,
    surface_gradient_z: i32,
    stone_depth_above: i32,
    stone_depth_below: i32,
    water_height: i32,
    env: Option<Arc<SurfaceEnv>>,
    chunk: Option<Volume>,
    surface_depth: i32,
    preliminary: Option<(Vec<f32>, Volume)>,
    secondary_cache: Cell<Option<(u64, f64)>>,
    min_surface_cache: Cell<Option<(u64, i32)>>,
    biome_cache: RefCell<Option<(u64, Arc<str>)>>,
}

impl MaterialContext {
    /// A context before any position was set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the chunk that is filled, for the rules that sample a function over it.
    /// Set it before the rules compile.
    pub fn set_chunk(&mut self, volume: Volume) {
        self.chunk = Some(volume);
    }

    /// The chunk that is filled; empty before [`Self::set_chunk`].
    #[must_use]
    pub fn chunk(&self) -> Volume {
        self.chunk.unwrap_or_else(|| Volume::new([0; 3], [0; 3]))
    }

    /// `updateXZ`: a new column.
    pub fn update_xz(&mut self, x: i32, z: i32, gradient_x: i32, gradient_z: i32) {
        self.xz_counter.set(self.xz_counter.get() + 1);
        self.y_counter.set(self.y_counter.get() + 1);
        self.block_x = x;
        self.block_z = z;
        self.surface_gradient_x = gradient_x;
        self.surface_gradient_z = gradient_z;
        self.surface_depth = self
            .env
            .as_ref()
            .map_or(0, |env| env.system.surface_depth(x, z));
    }

    /// `updateY`: a new block in the column.
    pub fn update_y(&mut self, above: i32, below: i32, water_height: i32, y: i32) {
        self.y_counter.set(self.y_counter.get() + 1);
        self.stone_depth_above = above;
        self.stone_depth_below = below;
        self.water_height = water_height;
        self.block_y = y;
    }

    /// The block X.
    #[must_use]
    pub fn block_x(&self) -> i32 {
        self.block_x
    }

    /// The block Y.
    #[must_use]
    pub fn block_y(&self) -> i32 {
        self.block_y
    }

    /// The block Z.
    #[must_use]
    pub fn block_z(&self) -> i32 {
        self.block_z
    }

    /// The surface gradient along X.
    #[must_use]
    pub fn surface_gradient_x(&self) -> i32 {
        self.surface_gradient_x
    }

    /// The surface gradient along Z.
    #[must_use]
    pub fn surface_gradient_z(&self) -> i32 {
        self.surface_gradient_z
    }

    /// Solid blocks above, this one included.
    #[must_use]
    pub fn stone_depth_above(&self) -> i32 {
        self.stone_depth_above
    }

    /// Solid blocks below, this one included.
    #[must_use]
    pub fn stone_depth_below(&self) -> i32 {
        self.stone_depth_below
    }

    /// The Y just above the fluid on top of this block, or `i32::MIN`.
    #[must_use]
    pub fn water_height(&self) -> i32 {
        self.water_height
    }
}

/// A value cached per column, as vanilla's `LazyXZCondition` does.
#[derive(Debug, Default)]
pub struct LazyXz<T: Copy> {
    last: Option<(u64, T)>,
}

impl<T: Copy> LazyXz<T> {
    /// A cache with no value.
    #[must_use]
    pub fn new() -> Self {
        Self { last: None }
    }

    /// The value for this column, computed once.
    pub fn get(&mut self, ctx: &MaterialContext, compute: impl FnOnce() -> T) -> T {
        let now = ctx.xz_counter.get();
        match self.last {
            Some((at, v)) if at == now => v,
            _ => {
                let v = compute();
                self.last = Some((now, v));
                v
            }
        }
    }
}

/// A value cached per block, as vanilla's `LazyYCondition` does.
#[derive(Debug, Default)]
pub struct LazyY<T: Copy> {
    last: Option<(u64, T)>,
}

impl<T: Copy> LazyY<T> {
    /// A cache with no value.
    #[must_use]
    pub fn new() -> Self {
        Self { last: None }
    }

    /// The value for this block, computed once.
    pub fn get(&mut self, ctx: &MaterialContext, compute: impl FnOnce() -> T) -> T {
        let now = ctx.y_counter.get();
        match self.last {
            Some((at, v)) if at == now => v,
            _ => {
                let v = compute();
                self.last = Some((now, v));
                v
            }
        }
    }
}
