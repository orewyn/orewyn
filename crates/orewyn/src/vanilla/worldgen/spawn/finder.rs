//! `NoiseSpawnFinder` and `SpawnTargetPoint`.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use crate::vanilla::worldgen::biome::{Parameter, quantize};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::density::{Sampler, compile};
use crate::vanilla::worldgen::math::{strict_cos, strict_sin};
use crate::vanilla::worldgen::state::RandomState;

/// `SpawnTargetPoint`: the climate that a spawn should have, as a density function and an
/// interval for each of the five climate values.
pub struct SpawnTargetPoint {
    parameters: Vec<(Sampler, Parameter)>,
}

impl SpawnTargetPoint {
    /// `sampleFitness`: the sum of the squared distances of the climate values to their intervals.
    fn fitness(&self, x: i32, y: i32, z: i32) -> i64 {
        self.parameters
            .iter()
            .map(|(function, parameter)| {
                let value = quantize(function.sample_value(x, y, z));
                let distance = parameter.distance(value);
                distance.wrapping_mul(distance)
            })
            .fold(0_i64, i64::wrapping_add)
    }
}

/// Reads the `spawn_target` list of a noise settings file.
///
/// # Errors
/// When a function cannot be compiled or an interval is malformed.
pub fn parse_spawn_targets(
    state: &RandomState,
    json: &Value,
) -> Result<Vec<SpawnTargetPoint>, DataError> {
    let bad = |what: &str| DataError::invalid(format!("spawn_target: {what}"));
    let points = json.as_array().ok_or_else(|| bad("not a list"))?;
    points
        .iter()
        .map(|point| {
            let map = point.as_object().ok_or_else(|| bad("not an object"))?;
            let mut parameters = Vec::with_capacity(map.len());
            for (name, interval) in map {
                let ends = interval
                    .as_array()
                    .filter(|a| a.len() == 2)
                    .ok_or_else(|| bad("interval"))?;
                let end = |i: usize| {
                    ends[i]
                        .as_f64()
                        .map(|f| quantize(java::d2f(f)))
                        .ok_or_else(|| bad("interval end"))
                };
                let function = compile(state, &Value::String(name.clone()))?;
                parameters.push((
                    function,
                    Parameter {
                        min: end(0)?,
                        max: end(1)?,
                    },
                ));
            }
            Ok(SpawnTargetPoint { parameters })
        })
        .collect()
}

/// The best position found so far and its fitness.
struct Best {
    x: i32,
    z: i32,
    fitness: i64,
}

fn position_and_fitness(points: &[SpawnTargetPoint], block_x: i32, block_z: i32) -> Best {
    let quart_x = (block_x >> 2) << 2;
    let quart_z = (block_z >> 2) << 2;
    let min_fitness = points
        .iter()
        .map(|p| p.fitness(quart_x, 0, quart_z))
        .min()
        .unwrap_or(i64::MAX);
    let distance_bias =
        i64::from(block_x) * i64::from(block_x) + i64::from(block_z) * i64::from(block_z);
    Best {
        x: block_x,
        z: block_z,
        fitness: min_fitness
            .wrapping_mul(2048 * 2048)
            .wrapping_add(distance_bias),
    }
}

fn radial_search(points: &[SpawnTargetPoint], best: &mut Best, max_radius: f32, increment: f32) {
    let mut angle = 0.0_f32;
    let mut radius = increment;
    let (origin_x, origin_z) = (best.x, best.z);
    while radius <= max_radius {
        let x = origin_x + java::d2i(strict_sin(f64::from(angle)) * f64::from(radius));
        let z = origin_z + java::d2i(strict_cos(f64::from(angle)) * f64::from(radius));
        let candidate = position_and_fitness(points, x, z);
        if candidate.fitness < best.fitness {
            *best = candidate;
        }
        angle += increment / radius;
        if f64::from(angle) > std::f64::consts::TAU {
            angle = 0.0;
            radius += increment;
        }
    }
}

/// `NoiseSpawnFinder.findSpawnPosition`: the block X and Z whose climate is closest to the
/// targets, searched in rings around the origin and then around the best so far.
// ponytail: the search origin of the second and third pass is the best so far, as in
// vanilla, so the passes cannot run in parallel. They cost about a thousand samples.
#[must_use]
pub fn find_spawn_position(points: &[SpawnTargetPoint]) -> (i32, i32) {
    let mut best = position_and_fitness(points, 0, 0);
    radial_search(points, &mut best, 2048.0, 512.0);
    radial_search(points, &mut best, 512.0, 32.0);
    (best.x, best.z)
}
