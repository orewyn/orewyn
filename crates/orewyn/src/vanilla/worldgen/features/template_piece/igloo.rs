//! `IglooPieces`: the dome, and in half of the igloos the ladder shaft and the laboratory
//! below it. The structure starts at Y 90 and each placement moves it onto the ground.

use crate::vanilla::worldgen::math::java;
use std::cell::Cell;
use std::rc::Rc;

use orewyn_shared::world::{Compound, Tag};

use super::{TemplatePiece, TemplateType, pivoted_box};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::Heightmap;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::region::ChunkData;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::piece::{Site, StructurePiece};
use crate::vanilla::worldgen::structure::{BBox, Mirror, Pos, Rotation};

/// The height the pieces are laid out from.
const BASE_Y: i32 = 90;

/// One of the three templates: its name, `PIVOTS` and `OFFSETS`.
#[derive(Debug)]
struct Part {
    name: &'static str,
    pivot: Pos,
    offset: Pos,
}

const TOP: Part = Part {
    name: "top",
    pivot: [3, 5, 5],
    offset: [0, 0, 0],
};
const MIDDLE: Part = Part {
    name: "middle",
    pivot: [1, 3, 1],
    offset: [2, -3, 4],
};
const BOTTOM: Part = Part {
    name: "bottom",
    pivot: [3, 6, 7],
    offset: [0, -3, -2],
};

#[derive(Debug)]
struct Igloo {
    part: &'static Part,
    /// How far the box was moved off [`BASE_Y`], once placed.
    moved: Cell<i32>,
}

/// The pieces of an igloo that starts in chunk `(cx, cz)`, in vanilla's order. `size` gives
/// the size of a template.
///
/// # Errors
/// When a template is missing.
pub(crate) fn pieces(
    random: &mut impl RandomSource,
    (cx, cz): (i32, i32),
    size: impl Fn(&str) -> Result<Pos, DataError>,
) -> Result<Vec<Rc<dyn StructurePiece>>, DataError> {
    let rotation = Rotation::ALL[java::index(random.next_int_bounded(4)) % 4];
    let mut parts = Vec::new();
    if random.next_double() < 0.5 {
        let depth = random.next_int_bounded(8) + 4;
        parts.push((&BOTTOM, depth * 3));
        parts.extend((0..depth - 1).map(|i| (&MIDDLE, i * 3)));
    }
    parts.push((&TOP, 0));
    parts
        .into_iter()
        .map(|(part, depth)| {
            let [dx, dy, dz] = part.offset;
            let position = [cx * 16 + dx, BASE_Y + dy - depth, cz * 16 + dz];
            let size = size(&format!("minecraft:igloo/{}", part.name))?;
            let piece: Rc<dyn StructurePiece> = Rc::new(TemplatePiece {
                folder: "igloo",
                name: part.name.to_owned(),
                position,
                rotation,
                mirror: Mirror::None,
                ignore: &["minecraft:structure_block"],
                depth: 0,
                bbox: pivoted_box(position, size, Mirror::None, rotation, part.pivot),
                kind: Rc::new(Igloo {
                    part,
                    moved: Cell::new(0),
                }),
            });
            Ok(piece)
        })
        .collect()
}

/// The world position of the template position `local`.
fn at(piece: &TemplatePiece, pivot: Pos, position: Pos, local: Pos) -> Pos {
    let [x, y, z] = pivoted_box(position, [1; 3], Mirror::None, Rotation::None, [0; 3]).min;
    let [dx, _, dz] = piece
        .rotation
        .apply([local[0] - pivot[0], 0, local[2] - pivot[2]]);
    [x + dx + pivot[0], y + local[1], z + dz + pivot[2]]
}

impl TemplateType for Igloo {
    fn id(&self) -> &'static str {
        "minecraft:iglu"
    }

    fn save(&self, piece: &TemplatePiece, data: &mut Compound) {
        let template = format!("minecraft:igloo/{}", self.part.name);
        data.insert("Template".to_owned(), Tag::String(template));
        let rotation = piece.rotation.saved_name().to_owned();
        data.insert("Rot".to_owned(), Tag::String(rotation));
    }

    fn pivot(&self) -> Pos {
        self.part.pivot
    }

    fn waterlogging(&self) -> bool {
        false
    }

    fn target(&self, ctx: &mut Ctx<'_>, site: &Site, piece: &TemplatePiece) -> Option<(Pos, BBox)> {
        let [ox, _, oz] = self.part.offset;
        let [x, y, z] = piece.position;
        let entrance = at(piece, self.part.pivot, piece.position, [3 - ox, 0, -oz]);
        let height = ctx
            .region
            .height(Heightmap::WorldSurfaceWg, entrance[0], entrance[2]);
        let moved = height - BASE_Y - 1;
        self.moved.set(moved);
        let b = self.bbox(piece);
        let chunks = (
            (b.min[0] >> 4, b.min[2] >> 4),
            (b.max[0] >> 4, b.max[2] >> 4),
        );
        ctx.region.keep_note(piece.position, [moved, 0], chunks);
        Some(([x, y + moved, z], site.chunk_box))
    }

    fn marker(&self, ctx: &mut Ctx<'_>, _: &Site, _: &TemplatePiece, name: &str, at: Pos) {
        if name != "chest" {
            return;
        }
        let [x, y, z] = at;
        ctx.region.set(
            x,
            y,
            z,
            crate::vanilla::worldgen::features::State::default(),
        );
        let below = ctx.region.get(x, y - 1, z);
        if ctx.region.shared.registry.name(below) == "minecraft:chest" {
            let seed = ctx.random.next_long();
            ctx.region
                .set_loot([x, y - 1, z], "minecraft:chests/igloo_chest", seed);
        }
    }

    /// The snow that closes the floor of an igloo without a ladder under its trapdoor.
    fn after(&self, ctx: &mut Ctx<'_>, _: &Site, piece: &TemplatePiece, position: Pos) {
        if self.part.name != TOP.name {
            return;
        }
        let [x, y, z] = at(piece, self.part.pivot, position, [3, 0, 5]);
        let below = ctx.region.get(x, y - 1, z);
        let registry = &ctx.region.shared.registry;
        let name = registry.name(below);
        if !registry.has(below, crate::vanilla::worldgen::features::flag::AIR)
            && name != "minecraft:ladder"
        {
            let snow = registry
                .default_state("minecraft:snow_block")
                .unwrap_or_default();
            ctx.region.set(x, y, z, snow);
        }
    }

    fn bbox(&self, piece: &TemplatePiece) -> BBox {
        piece.bbox.moved([0, self.moved.get(), 0])
    }

    fn restore(&self, piece: &TemplatePiece, chunk: Option<&ChunkData>) {
        let kept = chunk.and_then(|c| c.note(piece.position));
        self.moved.set(kept.map_or(0, |[moved, _]| moved));
    }
}
