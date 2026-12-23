//! `TemplateStructurePiece`: a coded structure piece that is one structure template.

use std::fmt;

use orewyn_world::structures::{CodedPiece, SavedPiece};
use orewyn_world::{Compound, Tag};

use super::feature::Ctx;
use super::template::{PlaceRandom, Placement, Processor, place};
use crate::worldgen::data::DataError;
use crate::worldgen::structure::piece::{Site, StructurePiece};
use crate::worldgen::structure::{BBox, Mirror, Pos, Rotation};

/// What sets one type of template piece apart.
pub(crate) trait TemplateType: fmt::Debug {
    /// The piece type, such as `minecraft:ecp`.
    fn id(&self) -> &'static str;

    /// The keys that the type saves besides the template and its position.
    fn save(&self, piece: &TemplatePiece, data: &mut Compound);

    /// `handleDataMarker`, for a marker inside the chunk.
    fn marker(&self, ctx: &mut Ctx<'_>, site: &Site, piece: &TemplatePiece, name: &str, at: Pos);
}

/// One placed template.
#[derive(Debug)]
pub(crate) struct TemplatePiece {
    /// The folder of the template, such as `end_city`.
    pub(crate) folder: &'static str,
    /// The template's name in the folder, which is what the piece saves.
    pub(crate) name: String,
    /// The template origin.
    pub(crate) position: Pos,
    pub(crate) rotation: Rotation,
    pub(crate) mirror: Mirror,
    /// The blocks of the template that are left out (`BlockIgnoreProcessor`).
    pub(crate) ignore: &'static [&'static str],
    /// `genDepth`.
    pub(crate) depth: i32,
    /// The box, from the template's size.
    pub(crate) bbox: BBox,
    pub(crate) kind: std::rc::Rc<dyn TemplateType>,
}

/// `StructureTemplate.getBoundingBox` of a template of `size`.
pub(crate) fn template_box(position: Pos, size: Pos, mirror: Mirror, rotation: Rotation) -> BBox {
    let far = rotation.apply(mirror.apply([size[0] - 1, size[1] - 1, size[2] - 1]));
    BBox::from_corners([0, 0, 0], far).moved(position)
}

impl StructurePiece for TemplatePiece {
    fn bounding_box(&self) -> BBox {
        self.bbox
    }

    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError> {
        let template = ctx
            .lib
            .template(&format!("minecraft:{}/{}", self.folder, self.name))?;
        let processors = [Processor::Ignore(self.ignore)];
        let placement = Placement {
            mirror: self.mirror,
            bounds: Some((site.chunk_box.min, site.chunk_box.max)),
            reference: site.pivot,
            random: PlaceRandom::Position,
            known_shape: false,
            ..Placement::new(self.rotation, &processors)
        };
        if place(ctx, &template, self.position, &placement) {
            for (at, name) in template.markers(ctx, self.position, &placement) {
                self.kind.marker(ctx, site, self, &name, at);
            }
        }
        Ok(())
    }

    fn save(&self) -> Option<SavedPiece> {
        let [x, y, z] = self.position;
        let mut data: Compound = [("TPX", x), ("TPY", y), ("TPZ", z)]
            .into_iter()
            .map(|(key, v)| (key.to_owned(), Tag::Int(v)))
            .collect();
        data.insert("Template".to_owned(), Tag::String(self.name.clone()));
        self.kind.save(self, &mut data);
        let ([x0, y0, z0], [x1, y1, z1]) = (self.bbox.min, self.bbox.max);
        Some(SavedPiece::Coded(CodedPiece {
            id: self.kind.id(),
            bounding_box: [x0, y0, z0, x1, y1, z1],
            // `TemplateStructurePiece` sets the orientation north.
            orientation: 2,
            depth: self.depth,
            data,
        }))
    }
}
