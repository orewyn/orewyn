//! The `tree` feature: trunk, foliage, root placers and decorators.

mod decorator;
mod fallen;
mod foliage;
mod leaves;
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
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::pos::Pos;
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::state_provider::StateProvider;

fn decorators(lib: &Library, v: &Value, key: &str) -> Result<Vec<Decorator>, DataError> {
    v[key]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| Decorator::parse(lib, d))
        .collect()
}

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
        let decorators = decorators(lib, v, "decorators")?;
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

    /// The tallest free height for the trunk.
    fn max_free_height(&self, p: &Placer, max_height: i32, tree_pos: Pos) -> i32 {
        for y in 0..=max_height + 1 {
            let r = self.size.at_height(max_height, y);
            for x in -r..=r {
                for z in -r..=r {
                    let pos = crate::vanilla::worldgen::features::pos::off(tree_pos, x, y, z);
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

    /// Places one tree.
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
        leaves::update(&mut p);
        true
    }
}
