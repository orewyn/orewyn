//! `PoolAliasLookup`: the pools a jigsaw structure swaps for others, drawn once per start.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeMap;

use serde_json::Value;

use crate::vanilla::worldgen::random::{LegacyRandom, PositionalFactory, RandomSource};
use crate::vanilla::worldgen::structure::geom::Pos;
use crate::vanilla::worldgen::structure::json::{full_id, path};

/// The alias table of one start.
#[derive(Default)]
pub(crate) struct Aliases(BTreeMap<String, String>);

impl Aliases {
    /// Resolves the `pool_aliases` of a structure at `pos`.
    pub(crate) fn new(bindings: &Value, pos: Pos, seed: i64) -> Self {
        let mut out = Self::default();
        let Some(bindings) = bindings.as_array() else {
            return out;
        };
        let mut random = LegacyRandom::new(seed)
            .fork_positional()
            .at(pos[0], pos[1], pos[2]);
        for binding in bindings {
            out.resolve(binding, &mut random);
        }
        out
    }

    fn resolve(&mut self, v: &Value, random: &mut LegacyRandom) {
        match path(v["type"].as_str().unwrap_or_default()) {
            "direct" => self.insert(&v["alias"], &v["target"]),
            "random" => {
                if let Some(data) = pick(&v["targets"], random) {
                    self.insert(&v["alias"], data);
                }
            }
            "random_group" => {
                if let Some(group) = pick(&v["groups"], random).and_then(Value::as_array) {
                    for binding in group {
                        self.resolve(binding, random);
                    }
                }
            }
            _ => {}
        }
    }

    fn insert(&mut self, alias: &Value, target: &Value) {
        if let (Some(a), Some(t)) = (alias.as_str(), target.as_str()) {
            self.0.insert(full_id(a), full_id(t));
        }
    }

    /// The pool to use for `id`.
    pub(crate) fn lookup<'a>(&'a self, id: &'a str) -> &'a str {
        self.0.get(id).map_or(id, String::as_str)
    }
}

/// `WeightedList.getRandomOrThrow` over `[{data, weight}]`.
fn pick<'a>(entries: &'a Value, random: &mut LegacyRandom) -> Option<&'a Value> {
    let entries = entries.as_array()?;
    let weight = |e: &Value| java::l2i(e["weight"].as_i64().unwrap_or(0));
    let total: i32 = entries.iter().map(weight).sum();
    let mut choice = random.next_int_bounded(total);
    for e in entries {
        choice -= weight(e);
        if choice < 0 {
            return Some(&e["data"]);
        }
    }
    None
}
