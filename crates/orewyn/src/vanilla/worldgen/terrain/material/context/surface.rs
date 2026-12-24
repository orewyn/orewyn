//! The accessors that surface conditions use: surface depth, the preliminary surface,
//! the biome, the sea level and the world state.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use super::MaterialContext;
use crate::vanilla::worldgen::math::floor;
use crate::vanilla::worldgen::terrain::material::env::SurfaceEnv;
use crate::vanilla::worldgen::volume::Volume;

/// How far below the preliminary surface the surface is built.
const BELOW_PRELIMINARY_SURFACE: i32 = 8;

impl MaterialContext {
    /// A context over a world: the surface conditions read its noises, biomes and surface.
    #[must_use]
    pub fn with_env(env: Arc<SurfaceEnv>) -> Self {
        Self {
            env: Some(env),
            ..Self::default()
        }
    }

    /// The world state, if this context has one.
    #[must_use]
    pub fn env(&self) -> Option<&Arc<SurfaceEnv>> {
        self.env.as_ref()
    }

    /// `set_preliminary_surface`: the preliminary surface levels of the chunk's columns, from
    /// `values` over a one-high `volume` with one block between points. Columns outside it
    /// are sampled at the point.
    pub fn set_preliminary_surface(&mut self, values: Vec<f32>, volume: Volume) {
        self.preliminary = Some((values, volume));
    }

    /// The surface depth of this column.
    #[must_use]
    pub fn surface_depth(&self) -> i32 {
        self.surface_depth
    }

    /// The secondary surface noise of this column, computed once for each column.
    #[must_use]
    pub fn surface_secondary(&self) -> f64 {
        let now = self.xz_counter.get();
        if let Some((at, value)) = self.secondary_cache.get()
            && at == now
        {
            return value;
        }
        let value = self.env.as_ref().map_or(0.0, |env| {
            env.system.surface_secondary(self.block_x, self.block_z)
        });
        self.secondary_cache.set(Some((now, value)));
        value
    }

    /// The sea level.
    #[must_use]
    pub fn sea_level(&self) -> i32 {
        self.env.as_ref().map_or(63, |env| env.system.sea_level())
    }

    /// The biome id at the context position, looked up once for each block.
    #[must_use]
    pub fn biome(&self) -> Arc<str> {
        let now = self.y_counter.get();
        if let Some((at, biome)) = &*self.biome_cache.borrow()
            && *at == now
        {
            return Arc::clone(biome);
        }
        let biome: Arc<str> = self.env.as_ref().map_or_else(
            || Arc::from("minecraft:plains"),
            |env| env.biome(self.block_x, self.block_y, self.block_z),
        );
        *self.biome_cache.borrow_mut() = Some((now, Arc::clone(&biome)));
        biome
    }

    /// `getMinSurfaceLevel`: the preliminary surface of the column plus its surface depth,
    /// less 8. Blocks at or above it are surface candidates.
    #[must_use]
    pub fn min_surface_level(&self) -> i32 {
        let now = self.xz_counter.get();
        if let Some((at, value)) = self.min_surface_cache.get()
            && at == now
        {
            return value;
        }
        let level = self.preliminary_level();
        let value = floor(f64::from(level)) + self.surface_depth - BELOW_PRELIMINARY_SURFACE;
        self.min_surface_cache.set(Some((now, value)));
        value
    }

    fn preliminary_level(&self) -> f32 {
        if let Some((values, volume)) = &self.preliminary {
            let (rx, rz) = (self.block_x - volume.min_x, self.block_z - volume.min_z);
            if rx >= 0
                && rz >= 0
                && java::index(rx) < volume.size_x
                && java::index(rz) < volume.size_z
                && let Some(value) = values.get(volume.index(java::index(rx), 0, java::index(rz)))
            {
                return *value;
            }
        }
        self.env.as_ref().map_or(0.0, |env| {
            env.preliminary_surface(self.block_x, self.block_z)
        })
    }
}
