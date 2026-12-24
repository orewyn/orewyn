//! `CaveWorldCarver`: caves, rooms and the Nether's caves.

use crate::vanilla::worldgen::math::java;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use serde_json::Value;

use super::ellipsoid::{ChunkPos, SkipChecker, can_reach, carve_ellipsoid};
use super::mask::CarverOutput;
use super::providers::{FloatProvider, HeightProvider, IntProvider};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::math::{cos, sin};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::state::Anchors;

/// The `minecraft:cave` carver.
#[derive(Clone, Debug)]
pub struct CaveCarver {
    pub(super) probability: f32,
    y: HeightProvider,
    count: IntProvider,
    thickness: FloatProvider,
    weird_thickness_bias: bool,
    room_vertical_radius_multiplier: FloatProvider,
    horizontal_radius_multiplier: FloatProvider,
    vertical_radius_multiplier: FloatProvider,
    start_vertical_radius_multiplier: FloatProvider,
    floor_level: FloatProvider,
}

/// What stays the same along one tunnel and its branches.
struct Tunnel<'a> {
    chunk: ChunkPos,
    horizontal_radius_multiplier: f64,
    vertical_radius_multiplier: f64,
    total: i32,
    skip: SkipChecker<'a>,
}

/// Where a tunnel is and where it points.
#[derive(Clone, Copy)]
struct Head {
    x: f64,
    y: f64,
    z: f64,
    thickness: f32,
    horizontal_rotation: f32,
    vertical_rotation: f32,
    step: i32,
    y_scale: f64,
}

impl CaveCarver {
    /// Reads a cave carver from its JSON.
    ///
    /// # Errors
    /// When a field is missing or a provider is not one that carvers use.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        let field = |key: &str| {
            v.get(key)
                .ok_or_else(|| DataError::invalid(format!("cave carver: missing {key}")))
        };
        Ok(Self {
            probability: java::d2f(field("probability")?.as_f64().unwrap_or_default()),
            y: HeightProvider::parse(field("y")?)?,
            count: IntProvider::parse(field("count")?)?,
            thickness: FloatProvider::parse(field("thickness")?)?,
            weird_thickness_bias: v
                .get("weird_thickness_bias")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            room_vertical_radius_multiplier: FloatProvider::parse(field(
                "room_vertical_radius_multiplier",
            )?)?,
            horizontal_radius_multiplier: FloatProvider::parse(field(
                "horizontal_radius_multiplier",
            )?)?,
            vertical_radius_multiplier: FloatProvider::parse(field("vertical_radius_multiplier")?)?,
            start_vertical_radius_multiplier: match v.get("start_vertical_radius_multiplier") {
                Some(p) => FloatProvider::parse(p)?,
                None => FloatProvider::Constant(1.0),
            },
            floor_level: FloatProvider::parse(field("floor_level")?)?,
        })
    }

    /// `carve`: the caves that start in `source`, as far as they reach `chunk`.
    pub fn carve<R: RandomSource>(
        &self,
        context: Anchors,
        random: &mut R,
        chunk: ChunkPos,
        source: ChunkPos,
        output: &mut dyn CarverOutput,
    ) {
        let max_distance = (4 * 2 - 1) << 4;
        let cave_count = self.count.sample(random);
        for _ in 0..cave_count {
            let x = f64::from(source.block_x(random.next_int_bounded(16)));
            let y = f64::from(self.y.sample(random, context));
            let z = f64::from(source.block_z(random.next_int_bounded(16)));
            let horizontal = f64::from(self.horizontal_radius_multiplier.sample(random));
            let vertical = f64::from(self.vertical_radius_multiplier.sample(random));
            let start_vertical = f64::from(self.start_vertical_radius_multiplier.sample(random));
            let floor_level = f64::from(self.floor_level.sample(random));
            let skip =
                move |xd: f64, yd: f64, zd: f64, _y: i32| should_skip(xd, yd, zd, floor_level);
            let mut tunnels = 1;
            if random.next_int_bounded(4) == 0 {
                let y_scale = f64::from(self.room_vertical_radius_multiplier.sample(random));
                let thickness = 1.0_f32 + random.next_float() * 6.0_f32;
                let horizontal_radius = 1.5 + f64::from(sin(f64::from(FRAC_PI_2)) * thickness);
                let vertical_radius = horizontal_radius * y_scale;
                carve_ellipsoid(
                    chunk,
                    x + 1.0,
                    y,
                    z,
                    horizontal_radius,
                    vertical_radius,
                    output,
                    &skip,
                );
                tunnels += random.next_int_bounded(4);
            }
            for _ in 0..tunnels {
                let horizontal_rotation = random.next_float() * TAU;
                let vertical_rotation = (random.next_float() - 0.5_f32) / 4.0_f32;
                let thickness = self.thickness(random);
                let distance = max_distance - random.next_int_bounded(max_distance / 4);
                let seed = random.next_long();
                let tunnel = Tunnel {
                    chunk,
                    horizontal_radius_multiplier: horizontal,
                    vertical_radius_multiplier: vertical,
                    total: distance,
                    skip: &skip,
                };
                let head = Head {
                    x,
                    y,
                    z,
                    thickness,
                    horizontal_rotation,
                    vertical_rotation,
                    step: 0,
                    y_scale: start_vertical,
                };
                create_tunnel(&tunnel, seed, head, output);
            }
        }
    }

    fn thickness<R: RandomSource>(&self, random: &mut R) -> f32 {
        let mut thickness = self.thickness.sample(random);
        if self.weird_thickness_bias && random.next_int_bounded(10) == 0 {
            thickness *= random.next_float() * random.next_float() * 3.0_f32 + 1.0_f32;
        }
        thickness
    }
}

fn create_tunnel(t: &Tunnel<'_>, seed: i64, head: Head, output: &mut dyn CarverOutput) {
    let Head {
        mut x,
        mut y,
        mut z,
        thickness,
        mut horizontal_rotation,
        mut vertical_rotation,
        step,
        y_scale,
    } = head;
    let dist = t.total;
    let mut random = LegacyRandom::new(seed);
    let split_point = random.next_int_bounded(dist / 2) + dist / 4;
    let steep = random.next_int_bounded(6) == 0;
    let mut y_rota = 0.0_f32;
    let mut x_rota = 0.0_f32;
    for current in step..dist {
        let horizontal_radius =
            1.5 + f64::from(sin(f64::from(PI * java::i2f(current) / java::i2f(dist))) * thickness);
        let vertical_radius = horizontal_radius * y_scale;
        let cos_x = cos(f64::from(vertical_rotation));
        x += f64::from(cos(f64::from(horizontal_rotation)) * cos_x);
        y += f64::from(sin(f64::from(vertical_rotation)));
        z += f64::from(sin(f64::from(horizontal_rotation)) * cos_x);
        vertical_rotation *= if steep { 0.92_f32 } else { 0.7_f32 };
        vertical_rotation += x_rota * 0.1_f32;
        horizontal_rotation += y_rota * 0.1_f32;
        x_rota *= 0.9_f32;
        y_rota *= 0.75_f32;
        x_rota += (random.next_float() - random.next_float()) * random.next_float() * 2.0_f32;
        y_rota += (random.next_float() - random.next_float()) * random.next_float() * 4.0_f32;
        if current == split_point && thickness > 1.0 {
            for sign in [-1.0_f32, 1.0_f32] {
                let branch_seed = random.next_long();
                let branch_thickness = random.next_float() * 0.5_f32 + 0.5_f32;
                let branch = Head {
                    x,
                    y,
                    z,
                    thickness: branch_thickness,
                    horizontal_rotation: horizontal_rotation + sign * FRAC_PI_2,
                    vertical_rotation: vertical_rotation / 3.0_f32,
                    step: current,
                    y_scale: 1.0,
                };
                create_tunnel(t, branch_seed, branch, output);
            }
            return;
        }
        if random.next_int_bounded(4) != 0 {
            if !can_reach(t.chunk, x, z, current, dist, thickness) {
                return;
            }
            carve_ellipsoid(
                t.chunk,
                x,
                y,
                z,
                horizontal_radius * t.horizontal_radius_multiplier,
                vertical_radius * t.vertical_radius_multiplier,
                output,
                t.skip,
            );
        }
    }
}

fn should_skip(xd: f64, yd: f64, zd: f64, floor_level: f64) -> bool {
    yd <= floor_level || xd * xd + yd * yd + zd * zd >= 1.0
}
