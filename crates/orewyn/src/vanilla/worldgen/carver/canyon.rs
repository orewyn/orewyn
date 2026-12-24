//! `CanyonWorldCarver`: ravines.

use crate::vanilla::worldgen::math::java;
use std::f32::consts::{PI, TAU};

use serde_json::Value;

use super::ellipsoid::{ChunkPos, can_reach, carve_ellipsoid};
use super::mask::CarverOutput;
use super::providers::{FloatProvider, HeightProvider};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::math::{cos, sin};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::state::Anchors;

/// The `minecraft:canyon` carver.
#[derive(Clone, Debug)]
pub struct CanyonCarver {
    pub(super) probability: f32,
    y: HeightProvider,
    vertical_rotation: FloatProvider,
    distance_factor: FloatProvider,
    thickness: FloatProvider,
    width_smoothness: i32,
    horizontal_radius_factor: FloatProvider,
    vertical_radius_default_factor: f32,
    vertical_radius_center_factor: f32,
    y_scale: FloatProvider,
}

impl CanyonCarver {
    /// Reads a canyon carver from its JSON.
    ///
    /// # Errors
    /// When a field is missing or a provider is not one that carvers use.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        let missing = |key: &str| DataError::invalid(format!("canyon carver: missing {key}"));
        let top = |key: &str| v.get(key).ok_or_else(|| missing(key));
        let shape = top("shape")?;
        let part = |key: &str| shape.get(key).ok_or_else(|| missing(key));
        let number = |key: &str| {
            part(key)?
                .as_f64()
                .map(java::d2f)
                .ok_or_else(|| missing(key))
        };
        Ok(Self {
            probability: java::d2f(top("probability")?.as_f64().unwrap_or_default()),
            y: HeightProvider::parse(top("y")?)?,
            vertical_rotation: FloatProvider::parse(top("vertical_rotation")?)?,
            distance_factor: FloatProvider::parse(part("distance_factor")?)?,
            thickness: FloatProvider::parse(part("thickness")?)?,
            width_smoothness: part("width_smoothness")?
                .as_i64()
                .and_then(|i| i32::try_from(i).ok())
                .ok_or_else(|| missing("width_smoothness"))?,
            horizontal_radius_factor: FloatProvider::parse(part("horizontal_radius_factor")?)?,
            vertical_radius_default_factor: number("vertical_radius_default_factor")?,
            vertical_radius_center_factor: number("vertical_radius_center_factor")?,
            y_scale: FloatProvider::parse(part("y_scale")?)?,
        })
    }

    /// `carve`: the canyon that starts in `source`, as far as it reaches `chunk`.
    pub fn carve<R: RandomSource>(
        &self,
        context: Anchors,
        random: &mut R,
        chunk: ChunkPos,
        source: ChunkPos,
        output: &mut dyn CarverOutput,
    ) {
        let max_distance = (4 * 2 - 1) * 16;
        let x = f64::from(source.block_x(random.next_int_bounded(16)));
        let y = f64::from(self.y.sample(random, context));
        let z = f64::from(source.block_z(random.next_int_bounded(16)));
        let horizontal_rotation = random.next_float() * TAU;
        let vertical_rotation = self.vertical_rotation.sample(random);
        let y_scale = f64::from(self.y_scale.sample(random));
        let thickness = self.thickness.sample(random);
        let distance = java::f2i(java::i2f(max_distance) * self.distance_factor.sample(random));
        let seed = random.next_long();
        let start = Start {
            x,
            y,
            z,
            thickness,
            horizontal_rotation,
            vertical_rotation,
            distance,
            y_scale,
        };
        self.do_carve(context, chunk, seed, start, output);
    }

    fn do_carve(
        &self,
        context: Anchors,
        chunk: ChunkPos,
        seed: i64,
        start: Start,
        output: &mut dyn CarverOutput,
    ) {
        let Start {
            mut x,
            mut y,
            mut z,
            thickness,
            mut horizontal_rotation,
            mut vertical_rotation,
            distance,
            y_scale,
        } = start;
        let mut random = LegacyRandom::new(seed);
        let widths = self.width_factors(context, &mut random);
        let mut y_rota = 0.0_f32;
        let mut x_rota = 0.0_f32;
        for step in 0..distance {
            let mut horizontal_radius = 1.5
                + f64::from(sin(f64::from(java::i2f(step) * PI / java::i2f(distance))) * thickness);
            let mut vertical_radius = horizontal_radius * y_scale;
            horizontal_radius *= f64::from(self.horizontal_radius_factor.sample(&mut random));
            vertical_radius = self.update_vertical_radius(
                &mut random,
                vertical_radius,
                java::i2f(distance),
                java::i2f(step),
            );
            let xc = cos(f64::from(vertical_rotation));
            let xs = sin(f64::from(vertical_rotation));
            x += f64::from(cos(f64::from(horizontal_rotation)) * xc);
            y += f64::from(xs);
            z += f64::from(sin(f64::from(horizontal_rotation)) * xc);
            vertical_rotation *= 0.7_f32;
            vertical_rotation += x_rota * 0.05_f32;
            horizontal_rotation += y_rota * 0.05_f32;
            x_rota *= 0.8_f32;
            y_rota *= 0.5_f32;
            x_rota += (random.next_float() - random.next_float()) * random.next_float() * 2.0_f32;
            y_rota += (random.next_float() - random.next_float()) * random.next_float() * 4.0_f32;
            if random.next_int_bounded(4) != 0 {
                if !can_reach(chunk, x, z, step, distance, thickness) {
                    return;
                }
                let min_y = context.min_y;
                let skip = |xd: f64, yd: f64, zd: f64, world_y: i32| {
                    let index = java::index(world_y - min_y);
                    (xd * xd + zd * zd) * f64::from(widths[index - 1]) + yd * yd / 6.0 >= 1.0
                };
                carve_ellipsoid(
                    chunk,
                    x,
                    y,
                    z,
                    horizontal_radius,
                    vertical_radius,
                    output,
                    &skip,
                );
            }
        }
    }

    fn width_factors<R: RandomSource>(&self, context: Anchors, random: &mut R) -> Vec<f32> {
        let mut widths = Vec::with_capacity(java::index(context.height.max(0)));
        let mut factor = 1.0_f32;
        for index in 0..context.height {
            if index == 0 || random.next_int_bounded(self.width_smoothness) == 0 {
                factor = 1.0_f32 + random.next_float() * random.next_float();
            }
            widths.push(factor * factor);
        }
        widths
    }

    fn update_vertical_radius<R: RandomSource>(
        &self,
        random: &mut R,
        vertical_radius: f64,
        distance: f32,
        step: f32,
    ) -> f64 {
        let multiplier = 1.0_f32 - (0.5_f32 - step / distance).abs() * 2.0_f32;
        let factor =
            self.vertical_radius_default_factor + self.vertical_radius_center_factor * multiplier;
        f64::from(factor) * vertical_radius * f64::from(random.next_float_between(0.75, 1.0))
    }
}

/// The first step of a canyon.
#[derive(Clone, Copy)]
struct Start {
    x: f64,
    y: f64,
    z: f64,
    thickness: f32,
    horizontal_rotation: f32,
    vertical_rotation: f32,
    distance: i32,
    y_scale: f64,
}
