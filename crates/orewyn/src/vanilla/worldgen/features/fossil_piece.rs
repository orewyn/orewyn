//! `NetherFossilPieces`: a nether fossil, one bone template with sometimes a dried ghast.

use crate::vanilla::worldgen::math::java;
use std::rc::Rc;

use orewyn_shared::world::structures::{CodedPiece, SavedPiece};
use orewyn_shared::world::{Compound, Tag};

use super::feature::Ctx;
use super::template::{PlaceRandom, Placement, Processor, place};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::{LegacyRandom, PositionalFactory, RandomSource};
use crate::vanilla::worldgen::structure::piece::{Site, StructurePiece};
use crate::vanilla::worldgen::structure::{BBox, Pos, Rotation};

/// How many templates there are, `nether_fossils/fossil_1` onwards.
const FOSSILS: i32 = 14;

/// `BlockIgnoreProcessor.STRUCTURE_AND_AIR`.
const PROCESSORS: [Processor; 1] = [Processor::Ignore(&[
    "minecraft:air",
    "minecraft:structure_block",
])];

#[derive(Debug)]
struct NetherFossil {
    template: String,
    position: Pos,
    rotation: Rotation,
    bbox: BBox,
}

/// `NetherFossilPieces.addPieces`: draws the rotation and the template of the fossil at
/// `position`. `size` answers the size of a template.
///
/// # Errors
/// When the template cannot be read.
pub(crate) fn nether_fossil(
    random: &mut LegacyRandom,
    position: Pos,
    size: impl FnOnce(&str) -> Result<Pos, DataError>,
) -> Result<Rc<dyn StructurePiece>, DataError> {
    let rotation = Rotation::ALL[java::index(random.next_int_bounded(4))];
    let number = random.next_int_bounded(FOSSILS) + 1;
    let template = format!("minecraft:nether_fossils/fossil_{number}");
    let bbox = rotation.template_box(position, size(&template)?);
    Ok(Rc::new(NetherFossil {
        template,
        position,
        rotation,
        bbox,
    }))
}

impl StructurePiece for NetherFossil {
    fn bounding_box(&self) -> BBox {
        self.bbox
    }

    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError> {
        // The chunk that meets the fossil places all of it.
        let bounds = site.chunk_box.union(self.bbox);
        let template = ctx.lib.template(&self.template)?;
        let placement = Placement {
            bounds: Some((bounds.min, bounds.max)),
            reference: site.pivot,
            random: PlaceRandom::Position,
            ..Placement::new(self.rotation, &PROCESSORS)
        };
        place(ctx, &template, self.position, &placement);
        dried_ghast(ctx, self.bbox);
        Ok(())
    }

    fn save(&self) -> Option<SavedPiece> {
        let [x, y, z] = self.position;
        let rotation = match self.rotation {
            Rotation::None => "NONE",
            Rotation::Clockwise90 => "CLOCKWISE_90",
            Rotation::Clockwise180 => "CLOCKWISE_180",
            Rotation::Counterclockwise90 => "COUNTERCLOCKWISE_90",
        };
        let data = Compound::from([
            ("TPX".into(), Tag::Int(x)),
            ("TPY".into(), Tag::Int(y)),
            ("TPZ".into(), Tag::Int(z)),
            ("Template".into(), Tag::String(self.template.clone())),
            ("Rot".into(), Tag::String(rotation.into())),
        ]);
        let ([x0, y0, z0], [x1, y1, z1]) = (self.bbox.min, self.bbox.max);
        Some(SavedPiece::Coded(CodedPiece {
            id: "minecraft:nefos",
            bounding_box: [x0, y0, z0, x1, y1, z1],
            // A template piece faces north.
            orientation: 2,
            depth: 0,
            data,
        }))
    }
}

/// `placeDriedGhast`: every other fossil has one on its floor, decided by its position.
fn dried_ghast(ctx: &mut Ctx<'_>, bbox: BBox) {
    let span = [0, 1, 2].map(|a| bbox.max[a] - bbox.min[a] + 1);
    let [cx, cy, cz] = [0, 1, 2].map(|a| bbox.min[a] + span[a] / 2);
    let mut random = LegacyRandom::new(ctx.region.seed)
        .fork_positional()
        .at(cx, cy, cz);
    if random.next_float() >= 0.5 {
        return;
    }
    let x = bbox.min[0] + random.next_int_bounded(span[0]);
    let z = bbox.min[2] + random.next_int_bounded(span[2]);
    let y = bbox.min[1];
    if ctx.region.is_air(x, y, z) {
        let registry = &ctx.region.shared.registry;
        let ghast = registry
            .default_state("minecraft:dried_ghast")
            .unwrap_or_default();
        let turn = Rotation::ALL[java::index(random.next_int_bounded(4))];
        let ghast = registry.rotate(ghast, turn);
        ctx.region.set(x, y, z, ghast);
    }
}
