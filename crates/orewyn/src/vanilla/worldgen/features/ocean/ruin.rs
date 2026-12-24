//! `OceanRuinPiece`: a ruin that has lost some of its blocks, with suspicious sand or gravel.

use orewyn_shared::world::structures::SavedPiece;
use orewyn_shared::world::{Compound, Tag};
use serde_json::json;

use super::spot::TemplateSpot;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::features::template::{Processor, parse_processors};
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::{BBox, Pos, Site, StructurePiece};

const IGNORED: [&str; 2] = ["minecraft:air", "minecraft:structure_block"];
/// The sea level of the overworld, the only dimension with ocean ruins.
const SEA_LEVEL: i32 = 63;

/// `OceanRuinStructure.Type`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Warmth {
    Warm,
    Cold,
}

#[derive(Debug)]
pub(crate) struct Ruin {
    spot: TemplateSpot,
    warmth: Warmth,
    integrity: f32,
    large: bool,
}

/// The processors of a ruin: its blocks rot away, and up to five of its sand or gravel
/// blocks become suspicious.
fn processors(lib: &Library, warmth: Warmth, integrity: f32) -> Result<Vec<Processor>, DataError> {
    let (ground, suspicious, table) = match warmth {
        Warmth::Warm => ("sand", "suspicious_sand", "warm"),
        Warmth::Cold => ("gravel", "suspicious_gravel", "cold"),
    };
    let rules = json!({
        "input_predicate": {
            "predicate_type": "minecraft:block_match",
            "block": format!("minecraft:{ground}"),
        },
        "location_predicate": { "predicate_type": "minecraft:always_true" },
        "output_state": format!("minecraft:{suspicious}"),
        "block_entity_modifier": {
            "type": "minecraft:append_loot",
            "loot_table": format!("minecraft:archaeology/ocean_ruin_{table}"),
        },
    });
    let capped = json!({ "processors": [{
        "processor_type": "minecraft:capped",
        "delegate": { "processor_type": "minecraft:rule", "rules": [rules] },
        "limit": 5,
    }] });
    let mut list = vec![
        Processor::Rot {
            integrity,
            blocks: None,
        },
        Processor::Ignore(&IGNORED),
    ];
    list.extend(parse_processors(lib, &capped)?);
    Ok(list)
}

impl Ruin {
    pub(crate) fn new(spot: TemplateSpot, warmth: Warmth, integrity: f32, large: bool) -> Self {
        Self {
            spot,
            warmth,
            integrity,
            large,
        }
    }

    /// `getHeight`: the floor at the near corner, or the lowest ground under the footprint
    /// when much of it hangs over a drop.
    fn settle(&self, ctx: &mut Ctx<'_>) {
        let [x, _, z] = self.spot.position();
        let floor = ctx.region.height(Heightmap::OceanFloorWg, x, z);
        let [width, _, depth] = self.spot.size;
        let end = self.spot.rotation.apply([width - 1, 0, depth - 1]);
        let (to_x, to_z) = (x + end[0], z + end[2]);
        let (top, mut lowest, mut hanging) = (floor - 1, 512, 0);
        let shared = &ctx.region.shared;
        let open = |x, y, z| {
            let state = ctx.region.get(x, y, z);
            let name = shared.registry.name(state);
            shared.registry.has(state, flag::AIR)
                || (shared.registry.has(state, flag::FLUID) && name != "minecraft:lava")
                || shared.blocks.contains("minecraft:ice", name)
        };
        for bz in z.min(to_z)..=z.max(to_z) {
            for bx in x.min(to_x)..=x.max(to_x) {
                let mut y = floor - 1;
                while open(bx, y, bz) && y > ctx.region.min_y() + 1 {
                    y -= 1;
                }
                lowest = lowest.min(y);
                hanging += i32::from(y < top - 2);
            }
        }
        let drops = top - lowest > 2 && hanging > (x - to_x).abs() - 2;
        self.spot.set_height(if drops { lowest + 1 } else { floor });
    }

    // ponytail: the drowned are not spawned, as worldgen writes no entities yet. Upgrade
    // path: entities in the feature region and in storage.
    fn marker(&self, ctx: &mut Ctx<'_>, [x, y, z]: Pos, marker: &str) {
        let registry = &ctx.region.shared.registry;
        let found = ctx.region.get(x, y, z);
        let wet = registry.has(found, flag::FLUID) && registry.name(found) != "minecraft:lava";
        let state = |name: &str| registry.default_state(name).unwrap_or_default();
        match marker {
            "chest" => {
                let chest = registry.with(
                    state("minecraft:chest"),
                    "waterlogged",
                    if wet { "true" } else { "false" },
                );
                let table = if self.large {
                    "minecraft:chests/underwater_ruin_big"
                } else {
                    "minecraft:chests/underwater_ruin_small"
                };
                ctx.region.set(x, y, z, chest);
                let seed = ctx.random.next_long();
                ctx.region.set_loot([x, y, z], table, seed);
            }
            "drowned" => {
                let fill = if y > SEA_LEVEL {
                    state("minecraft:air")
                } else {
                    state("minecraft:water")
                };
                ctx.region.set(x, y, z, fill);
            }
            _ => {}
        }
    }
}

impl StructurePiece for Ruin {
    fn bounding_box(&self) -> BBox {
        self.spot.bbox()
    }

    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError> {
        self.settle(ctx);
        let processors = processors(ctx.lib, self.warmth, self.integrity)?;
        for (pos, marker) in self.spot.place(ctx, site, &processors)? {
            self.marker(ctx, pos, &marker);
        }
        Ok(())
    }

    fn save(&self) -> Option<SavedPiece> {
        let warmth = match self.warmth {
            Warmth::Warm => "WARM",
            Warmth::Cold => "COLD",
        };
        let data = Compound::from([
            ("Integrity".into(), Tag::Float(self.integrity)),
            ("BiomeType".into(), Tag::String(warmth.into())),
            ("IsLarge".into(), Tag::Byte(i8::from(self.large))),
        ]);
        Some(SavedPiece::Coded(self.spot.saved("minecraft:orp", data)))
    }
}
