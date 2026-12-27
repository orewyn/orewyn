//! Decorators that hang blocks on leaves or logs.

use crate::vanilla::worldgen::features::provider::int;
use crate::vanilla::worldgen::math::java;
use std::collections::BTreeSet;

use serde_json::Value;

use super::Context;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::pos::{Pos, rel};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::random::shuffle;

fn directions(v: &Value) -> Result<Vec<Dir>, DataError> {
    v["directions"]
        .as_array()
        .ok_or_else(|| bad("directions"))?
        .iter()
        .map(|d| {
            d.as_str()
                .and_then(Dir::parse)
                .ok_or_else(|| bad("direction"))
        })
        .collect()
}

fn prob(v: &Value) -> Result<f32, DataError> {
    v["probability"]
        .as_f64()
        .map(java::d2f)
        .ok_or_else(|| bad("probability"))
}

/// `attached_to_leaves`.
pub struct ToLeaves {
    probability: f32,
    radius_xz: i32,
    radius_y: i32,
    provider: StateProvider,
    required_empty: i32,
    directions: Vec<Dir>,
}

impl ToLeaves {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            probability: prob(v)?,
            radius_xz: int(v, "exclusion_radius_xz")?,
            radius_y: int(v, "exclusion_radius_y")?,
            provider: StateProvider::parse(lib, &v["block_provider"])?,
            required_empty: int(v, "required_empty_blocks")?,
            directions: directions(v)?,
        })
    }

    pub(super) fn place(&self, c: &mut Context) {
        let mut blacklist: BTreeSet<Pos> = BTreeSet::new();
        let mut leaves = c.leaves.clone();
        shuffle(&mut leaves, c.p.random);
        for leaf in leaves {
            let i = java::index(
                c.p.random
                    .next_int_bounded(java::count(self.directions.len())),
            );
            let dir = self.directions[i];
            let at = rel(leaf, dir, 1);
            if blacklist.contains(&at) || c.p.random.next_float() >= self.probability {
                continue;
            }
            if !(1..=self.required_empty).all(|n| c.is_air(rel(leaf, dir, n))) {
                continue;
            }
            for x in at[0] - self.radius_xz..=at[0] + self.radius_xz {
                for y in at[1] - self.radius_y..=at[1] + self.radius_y {
                    for z in at[2] - self.radius_xz..=at[2] + self.radius_xz {
                        blacklist.insert([x, y, z]);
                    }
                }
            }
            let state = self.provider.get(c.p.region, c.p.random, at);
            c.set(at, state);
        }
    }
}

/// `attached_to_logs`.
pub struct ToLogs {
    probability: f32,
    provider: StateProvider,
    directions: Vec<Dir>,
}

impl ToLogs {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            probability: prob(v)?,
            provider: StateProvider::parse(lib, &v["block_provider"])?,
            directions: directions(v)?,
        })
    }

    pub(super) fn place(&self, c: &mut Context) {
        let mut logs = c.logs.clone();
        shuffle(&mut logs, c.p.random);
        for log in logs {
            let i = java::index(
                c.p.random
                    .next_int_bounded(java::count(self.directions.len())),
            );
            let at = rel(log, self.directions[i], 1);
            if c.p.random.next_float() <= self.probability && c.is_air(at) {
                let state = self.provider.get(c.p.region, c.p.random, at);
                c.set(at, state);
            }
        }
    }
}
