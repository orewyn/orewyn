//! The `tree` feature (`TreeFeature`): trunk, foliage, root placers and decorators.

mod decorator;
mod fallen;
mod foliage;
mod placer;
mod posset;
mod root;
mod size;
mod trunk;

use serde_json::Value;

use self::decorator::{Context, Decorator};
pub(super) use self::fallen::Fallen;
use self::foliage::Foliage;
use self::placer::{Placer, Providers};
use self::root::Root;
use self::size::Size;
use self::trunk::Trunk;
use super::Ctx;
use crate::worldgen::data::DataError;
use crate::worldgen::features::library::Library;
use crate::worldgen::features::pos::Pos;
use crate::worldgen::features::predicate::Dir;
use crate::worldgen::features::provider::bad;
use crate::worldgen::features::state_provider::StateProvider;

/// A configured `tree` feature.
pub struct Tree {
    providers: Providers,
    trunk: Trunk,
    foliage: Foliage,
    root: Option<Root>,
    size: Size,
    decorators: Vec<Decorator>,
    ignore_vines: bool,
}

/// Places a configured feature of a name with the placer's region and random source.
pub(super) fn place_named(p: &mut Placer, name: &str, origin: Pos) {
    let Ok(feature) = p.lib.configured_from(&Value::String(name.to_owned())) else {
        return;
    };
    let mut ctx = Ctx {
        region: &mut *p.region,
        random: &mut *p.random,
        lib: p.lib,
    };
    feature.place(&mut ctx, origin);
}

impl Tree {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let provider = |key: &str| StateProvider::parse(lib, v.get(key).ok_or_else(|| bad(key))?);
        let decorators = v["decorators"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|d| Decorator::parse(lib, d))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            providers: Providers {
                trunk: provider("trunk_provider")?,
                foliage: Some(provider("foliage_provider")?),
                below_trunk: Some(provider("below_trunk_provider")?),
            },
            trunk: Trunk::parse(&v["trunk_placer"])?,
            foliage: Foliage::parse(&v["foliage_placer"])?,
            root: v
                .get("root_placer")
                .map(|r| Root::parse(lib, r))
                .transpose()?,
            size: Size::parse(&v["minimum_size"])?,
            decorators,
            ignore_vines: v["ignore_vines"].as_bool().unwrap_or(false),
        })
    }

    /// `getMaxFreeTreeHeight`.
    fn max_free_height(&self, p: &Placer, max_height: i32, tree_pos: Pos) -> i32 {
        for y in 0..=max_height + 1 {
            let r = self.size.at_height(max_height, y);
            for x in -r..=r {
                for z in -r..=r {
                    let pos = crate::worldgen::features::pos::off(tree_pos, x, y, z);
                    if !self.trunk.is_free(p, pos)
                        || (!self.ignore_vines && p.is_block(pos, "minecraft:vine"))
                    {
                        return y - 2;
                    }
                }
            }
        }
        max_height
    }

    /// `doPlace`.
    fn do_place(&self, p: &mut Placer, origin: Pos) -> bool {
        let tree_height = self.trunk.tree_height(p.random);
        let foliage_height = self.foliage.height(p.random, tree_height);
        let trunk_height = tree_height - foliage_height;
        let leaf_radius = self.foliage.leaf_radius(p.random, trunk_height);
        let trunk_origin = match &self.root {
            Some(r) => r.trunk_origin(p, origin),
            None => origin,
        };
        let min_y = origin[1].min(trunk_origin[1]);
        let max_y = origin[1].max(trunk_origin[1]) + tree_height + 1;
        if min_y < p.region.min_y() + 1 || max_y > p.region.max_y() + 1 {
            return false;
        }
        let clipped = self.max_free_height(p, tree_height, trunk_origin);
        let enough = clipped >= tree_height
            || self
                .size
                .min_clipped_height
                .is_some_and(|min| clipped >= min);
        if !enough {
            return false;
        }
        if let Some(r) = &self.root
            && !r.place(p, origin, trunk_origin)
        {
            return false;
        }
        let attachments = self.trunk.place(p, clipped, trunk_origin);
        for att in &attachments {
            self.foliage.create(p, att, foliage_height, leaf_radius);
        }
        true
    }

    /// `place(level, generator, random, origin)`.
    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let mut p = Placer::new(ctx, &self.providers);
        let ok = self.do_place(&mut p, origin);
        if !ok || (p.trunks.is_empty() && p.foliage.is_empty()) {
            return false;
        }
        if !self.decorators.is_empty() {
            let (logs, leaves, roots) = (
                p.trunks.sorted_by_y(),
                p.foliage.sorted_by_y(),
                p.roots.sorted_by_y(),
            );
            let mut c = Context {
                p: &mut p,
                logs,
                leaves,
                roots,
            };
            for d in &self.decorators {
                d.place(&mut c);
            }
        }
        update_leaves(&mut p);
        true
    }
}

/// `updateLeaves`: the distance of the leaves around the logs.
///
/// ponytail: `StructureTemplate.updateShapeAtEdge` is not ported; it only schedules leaf ticks
/// and changes a vine that lost its support. Upgrade path: port `updateShape` per block class.
fn update_leaves(p: &mut Placer) {
    let all: Vec<Pos> = [&p.roots, &p.trunks, &p.foliage, &p.decorations]
        .iter()
        .flat_map(|s| s.insertion_order().iter().copied())
        .collect();
    let mut lo = all[0];
    let mut hi = all[0];
    for q in &all {
        for i in 0..3 {
            lo[i] = lo[i].min(q[i]);
            hi[i] = hi[i].max(q[i]);
        }
    }
    let span = [hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1];
    let index = |q: Pos| ((q[0] - lo[0]) * span[1] + (q[1] - lo[1])) * span[2] + (q[2] - lo[2]);
    let mut shape = vec![false; (span[0] * span[1] * span[2]) as usize];
    for set in [&p.trunks, &p.decorations, &p.roots] {
        for q in set.insertion_order() {
            shape[index(*q) as usize] = true;
        }
    }
    let mut check = p.trunks.java_order();
    let mut next: Vec<Pos> = Vec::new();
    let mut distance = 0;
    while !check.is_empty() || !next.is_empty() {
        if check.is_empty() {
            check.append(&mut next);
            distance += 1;
        }
        let Some(at) = check.pop() else { break };
        let nd = distance + 1;
        for dir in Dir::ALL {
            let n = dir.from(at);
            let inside = (0..3).all(|i| n[i] >= lo[i] && n[i] <= hi[i]);
            if !inside || shape[index(n) as usize] {
                continue;
            }
            let state = p.get(n);
            let existing = p
                .region
                .shared
                .registry
                .get(state, "distance")
                .and_then(|d| d.parse::<i32>().ok());
            if existing.is_some_and(|e| e >= nd) {
                let new = p.with(state, "distance", &nd.to_string());
                p.region.set(n[0], n[1], n[2], new);
                shape[index(n) as usize] = true;
                if nd + 1 < 7 {
                    next.push(n);
                }
            }
        }
    }
}
