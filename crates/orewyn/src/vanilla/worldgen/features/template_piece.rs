//! `TemplateStructurePiece`: a coded structure piece that is one structure template.

use crate::vanilla::worldgen::structure::{BBox, Mirror, Pos, Rotation};

/// `StructureTemplate.getBoundingBox` of a template of `size`.
#[allow(
    dead_code,
    reason = "end cities and mansions build their boxes with it"
)]
pub(crate) fn template_box(position: Pos, size: Pos, mirror: Mirror, rotation: Rotation) -> BBox {
    let far = rotation.apply(mirror.apply([size[0] - 1, size[1] - 1, size[2] - 1]));
    BBox::from_corners([0, 0, 0], far).moved(position)
}
