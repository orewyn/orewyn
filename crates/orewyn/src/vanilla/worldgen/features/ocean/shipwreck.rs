//! `ShipwreckPiece`.

use std::cell::Cell;

use orewyn_shared::world::structures::SavedPiece;
use orewyn_shared::world::{Compound, Tag};

use super::spot::TemplateSpot;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::template::Processor;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::{BBox, Site, StructurePiece};

/// The data markers of a hull and the loot of the chest under each.
const CHESTS: [(&str, &str); 3] = [
    ("map_chest", "minecraft:chests/shipwreck_map"),
    ("treasure_chest", "minecraft:chests/shipwreck_treasure"),
    ("supply_chest", "minecraft:chests/shipwreck_supply"),
];

const IGNORED: [&str; 2] = ["minecraft:air", "minecraft:structure_block"];

#[derive(Debug)]
pub(crate) struct Shipwreck {
    spot: TemplateSpot,
    beached: bool,
    settled: Cell<bool>,
}

impl Shipwreck {
    pub(crate) fn new(spot: TemplateSpot, beached: bool) -> Self {
        Self {
            spot,
            beached,
            settled: Cell::new(false),
        }
    }

    /// The height the hull sits at: the mean of the ground under it, or for a beached one a
    /// little below the lowest.
    fn height(&self, ctx: &mut Ctx<'_>) -> i32 {
        let map = if self.beached {
            Heightmap::WorldSurfaceWg
        } else {
            Heightmap::OceanFloorWg
        };
        let [x, _, z] = self.spot.position();
        let [width, tall, depth] = self.spot.size;
        let (mut lowest, mut total) = (ctx.region.max_y() + 1, 0);
        // Vanilla measures the unturned footprint.
        for dz in 0..depth {
            for dx in 0..width {
                let y = ctx.region.height(map, x + dx, z + dz);
                total += y;
                lowest = lowest.min(y);
            }
        }
        if self.beached {
            lowest - tall / 2 - ctx.random.next_int_bounded(3)
        } else {
            total / (width * depth).max(1)
        }
    }
}

impl StructurePiece for Shipwreck {
    fn bounding_box(&self) -> BBox {
        self.spot.bbox()
    }

    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError> {
        // ponytail: the height is kept in the piece, as in vanilla, so a worker that has
        // decorated another chunk of the hull reuses it (the buried treasure's saved box
        // likewise). Upgrade path: a note that the region keeps with the chunks.
        // Every hull fits the 32 blocks that vanilla settles here; a datapack's longer one
        // would need its height at layout.
        if !self.settled.replace(true) {
            let y = self.height(ctx);
            self.spot.set_height(y);
        }
        let processors = [Processor::Ignore(&IGNORED)];
        for ([x, y, z], marker) in self.spot.place(ctx, site, &processors)? {
            let Some((_, table)) = CHESTS.iter().find(|(name, _)| *name == marker) else {
                continue;
            };
            if ctx.region.block_entity(x, y - 1, z).is_some() {
                let seed = ctx.random.next_long();
                ctx.region.set_loot([x, y - 1, z], table, seed);
            }
        }
        Ok(())
    }

    fn save(&self) -> Option<SavedPiece> {
        let flag = |b: bool| Tag::Byte(i8::from(b));
        let data = Compound::from([
            ("isBeached".into(), flag(self.beached)),
            ("height_adjusted".into(), flag(self.settled.get())),
        ]);
        Some(SavedPiece::Coded(
            self.spot.saved("minecraft:shipwreck", data),
        ))
    }
}
