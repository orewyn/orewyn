//! `TemplateStructurePiece`: a template at a position that moves to its height.

use std::cell::Cell;

use orewyn_shared::world::structures::CodedPiece;
use orewyn_shared::world::{Compound, Tag};

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::template::{PlaceRandom, Placement, Processor, place};
use crate::vanilla::worldgen::structure::coded::Frame;
use crate::vanilla::worldgen::structure::{BBox, Direction, Pos, Rotation, Site};

/// One template of a structure piece.
#[derive(Debug)]
pub(crate) struct TemplateSpot {
    name: String,
    /// The size before rotation.
    pub(super) size: Pos,
    position: Cell<Pos>,
    pub(super) rotation: Rotation,
    pivot: Pos,
}

impl TemplateSpot {
    pub(crate) fn new(
        name: String,
        size: Pos,
        position: Pos,
        rotation: Rotation,
        pivot: Pos,
    ) -> Self {
        Self {
            name,
            size,
            position: Cell::new(position),
            rotation,
            pivot,
        }
    }

    /// `templatePosition`.
    pub(super) fn position(&self) -> Pos {
        self.position.get()
    }

    /// Moves the template to the height `y`.
    pub(super) fn set_height(&self, y: i32) {
        let [x, _, z] = self.position.get();
        self.position.set([x, y, z]);
    }

    /// `StructureTemplate.getBoundingBox`.
    pub(super) fn bbox(&self) -> BBox {
        let [x, y, z] = self.position.get();
        let turn = |p: Pos| {
            let from = [p[0] - self.pivot[0], p[1], p[2] - self.pivot[2]];
            let [dx, dy, dz] = self.rotation.apply(from);
            [x + dx + self.pivot[0], y + dy, z + dz + self.pivot[2]]
        };
        let [w, h, d] = self.size;
        BBox::around(turn([0; 3]), turn([w - 1, h - 1, d - 1]))
    }

    /// `TemplateStructurePiece.postProcess`: places the template's blocks of the chunk and
    /// returns its data markers there.
    pub(super) fn place(
        &self,
        ctx: &mut Ctx<'_>,
        site: &Site,
        processors: &[Processor],
    ) -> Result<Vec<(Pos, String)>, DataError> {
        let template = ctx.lib.template(&self.name)?;
        let at = self.position.get();
        let BBox { min, max } = site.chunk_box;
        let placement = Placement {
            pivot: self.pivot,
            bounds: Some((min, max)),
            reference: site.pivot,
            random: PlaceRandom::Position,
            known_shape: false,
            ..Placement::new(self.rotation, processors)
        };
        if !place(ctx, &template, at, &placement) {
            return Ok(Vec::new());
        }
        Ok(template.markers(ctx, at, &placement))
    }

    /// `Rotation`'s name, as saved.
    pub(super) fn rotation_name(&self) -> &'static str {
        match self.rotation {
            Rotation::None => "NONE",
            Rotation::Clockwise90 => "CLOCKWISE_90",
            Rotation::Clockwise180 => "CLOCKWISE_180",
            Rotation::Counterclockwise90 => "COUNTERCLOCKWISE_90",
        }
    }

    /// The saved form of the piece type `id`, with its own keys in `data`.
    pub(super) fn saved(&self, id: &'static str, mut data: Compound) -> CodedPiece {
        let [x, y, z] = self.position.get();
        for (key, value) in [("TPX", x), ("TPY", y), ("TPZ", z)] {
            data.insert(key.into(), Tag::Int(value));
        }
        data.insert("Template".into(), Tag::String(self.name.clone()));
        data.insert("Rot".into(), Tag::String(self.rotation_name().into()));
        Frame::new(self.bbox(), Some(Direction::North), 0).saved(id, data)
    }
}
