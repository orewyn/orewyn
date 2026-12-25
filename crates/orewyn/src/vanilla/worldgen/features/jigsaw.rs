//! `PoolElementStructurePiece.postProcess`: a jigsaw piece as blocks.

use std::sync::Arc;

use orewyn_shared::world::structures::SavedPiece;
use serde_json::Value;

use super::feature::Ctx;
use super::library::Library;
use super::placed::place_placed;
use super::template::{PlaceRandom, Placement, Processor, Template, parse_processors, place};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::structure::piece::{Site, StructurePiece};
use crate::vanilla::worldgen::structure::{BBox, Element, ElementKind, Piece, saved_jigsaw};

/// The processors of one single pool element, in the order vanilla runs them.
pub(super) struct PoolElement {
    processors: Vec<Processor>,
    /// `override_liquid_settings`.
    waterlogging: Option<bool>,
}

impl PoolElement {
    /// `SinglePoolElement.getSettings`, from the element's data.
    pub(super) fn load(lib: &Library, element: &Element, legacy: bool) -> Result<Self, DataError> {
        let json: Value = serde_json::from_str(&element.source)
            .map_err(|e| DataError::invalid(format!("pool element: {e}")))?;
        let mut processors = vec![Processor::ReplaceJigsaws];
        if !legacy {
            processors.insert(0, Processor::Ignore(&["minecraft:structure_block"]));
        }
        processors.extend(parse_processors(lib, &json["processors"])?);
        if !element.rigid {
            processors.push(Processor::Gravity {
                map: super::heightmap::Heightmap::WorldSurfaceWg,
                offset: -1,
            });
        }
        if legacy {
            processors.push(Processor::Ignore(&[
                "minecraft:air",
                "minecraft:structure_block",
            ]));
        }
        let waterlogging = json["override_liquid_settings"]
            .as_str()
            .map(|s| s == "apply_waterlogging");
        Ok(Self {
            processors,
            waterlogging,
        })
    }
}

/// A jigsaw piece in a start, with what its structure says about placing it.
#[derive(Debug)]
pub(crate) struct JigsawStructurePiece {
    pub(crate) piece: Piece,
    /// The structure's `liquid_settings`.
    pub(crate) waterlogging: bool,
    /// The jigsaws stay, as a jigsaw block may ask.
    pub(crate) keep_jigsaws: bool,
}

/// What every element of one piece is placed with.
struct Spot<'a> {
    piece: &'a Piece,
    site: &'a Site,
    waterlogging: bool,
    keep_jigsaws: bool,
}

/// `StructurePoolElement.place`; false stops a list element.
fn place_element(ctx: &mut Ctx<'_>, element: &Element, spot: &Spot) -> Result<bool, DataError> {
    Ok(match &element.kind {
        ElementKind::Single { template, legacy } => {
            let lib = ctx.lib;
            let loaded: Arc<Template> = lib.template(template)?;
            let settings = lib.pool_element(element, *legacy)?;
            let BBox { min, max } = spot.site.chunk_box;
            let placement = Placement {
                bounds: Some((min, max)),
                waterlogging: settings.waterlogging.unwrap_or(spot.waterlogging),
                reference: spot.site.pivot,
                random: PlaceRandom::Position,
                keep_jigsaws: spot.keep_jigsaws,
                ..Placement::new(spot.piece.rotation, &settings.processors)
            };
            place(ctx, &loaded, spot.piece.position, &placement)
        }
        ElementKind::List(parts) => {
            for part in parts {
                if !place_element(ctx, part, spot)? {
                    return Ok(false);
                }
            }
            true
        }
        ElementKind::Feature(name) => {
            let placed = ctx.lib.placed(name)?;
            place_placed(ctx, &placed, spot.piece.position, None)
        }
        ElementKind::Empty => true,
    })
}

impl StructurePiece for JigsawStructurePiece {
    fn bounding_box(&self) -> BBox {
        self.piece.bbox
    }

    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError> {
        let spot = Spot {
            piece: &self.piece,
            site,
            waterlogging: self.waterlogging,
            keep_jigsaws: self.keep_jigsaws,
        };
        place_element(ctx, &self.piece.element, &spot)?;
        Ok(())
    }

    fn as_jigsaw(&self) -> Option<&Piece> {
        Some(&self.piece)
    }

    fn save(&self) -> Option<SavedPiece> {
        Some(SavedPiece::Jigsaw(saved_jigsaw(&self.piece)))
    }
}
