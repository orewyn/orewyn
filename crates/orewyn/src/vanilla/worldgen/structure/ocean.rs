//! The layout of shipwrecks and ocean ruins: which templates, where and how turned.

use crate::vanilla::worldgen::math::java;
use std::rc::Rc;

use serde_json::Value;

use super::context::Context;
use super::data::StructureDef;
use super::generate::{Made, on_top};
use super::geom::{BBox, Pos, Rotation};
use super::heights::Surface;
use super::piece::StructurePiece;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::ocean::{Ruin, Shipwreck, TemplateSpot, Warmth};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

mod names;

use names::{BEACHED, BIG_COLD, BIG_WARM, COLD, FLOATING, WARM};

/// The height at which templates wait until their chunk is decorated.
const LAYOUT_Y: i32 = 90;

/// The point about which a shipwreck turns.
const HULL_PIVOT: Pos = [4, 0, 15];

fn rotation(random: &mut LegacyRandom) -> Rotation {
    Rotation::ALL[java::index(random.next_int_bounded(4))]
}

fn pick<'a>(random: &mut LegacyRandom, names: &[&'a str]) -> &'a str {
    names[java::index(random.next_int_bounded(java::count(names.len())))]
}

/// A template with its size, placed at `position`.
fn spot(
    ctx: &Context<'_>,
    name: String,
    position: Pos,
    rotation: Rotation,
    pivot: Pos,
) -> Result<TemplateSpot, DataError> {
    let size = ctx.library.template(&name)?.size;
    Ok(TemplateSpot::new(name, size, position, rotation, pivot))
}

/// `ShipwreckStructure.generatePieces`.
fn shipwreck(
    ctx: &Context<'_>,
    random: &mut LegacyRandom,
    (cx, cz): (i32, i32),
    beached: bool,
) -> Result<Vec<Rc<dyn StructurePiece>>, DataError> {
    let rotation = rotation(random);
    let names: &[&str] = if beached { &BEACHED } else { &FLOATING };
    let name = format!("minecraft:shipwreck/{}", pick(random, names));
    let at = [cx * 16, LAYOUT_Y, cz * 16];
    let spot = spot(ctx, name, at, rotation, HULL_PIVOT)?;
    Ok(vec![Rc::new(Shipwreck::new(spot, beached))])
}

/// What the ruins of one structure share.
struct Ruins<'a, 'c> {
    ctx: &'a Context<'c>,
    warmth: Warmth,
    pieces: Vec<Rc<dyn StructurePiece>>,
}

impl Ruins<'_, '_> {
    /// `addPiece`: one warm ruin, or the three layers of a cold one.
    fn add(
        &mut self,
        random: &mut LegacyRandom,
        at: Pos,
        rotation: Rotation,
        large: bool,
    ) -> Result<(), DataError> {
        let integrity = if large { 0.9 } else { 0.8 };
        let layers: Vec<(String, f32)> = match self.warmth {
            Warmth::Warm => {
                let names: &[&str] = if large { &BIG_WARM } else { &WARM };
                vec![(pick(random, names).to_owned(), integrity)]
            }
            Warmth::Cold => {
                let numbers: &[&str] = if large { &BIG_COLD } else { &COLD };
                let number = pick(random, numbers);
                let big = if large { "big_" } else { "" };
                [("brick", integrity), ("cracked", 0.7), ("mossy", 0.5)]
                    .map(|(kind, i)| (format!("{big}{kind}_{number}"), i))
                    .into()
            }
        };
        for (name, integrity) in layers {
            let name = format!("minecraft:underwater_ruin/{name}");
            let spot = spot(self.ctx, name, at, rotation, [0; 3])?;
            let ruin = Ruin::new(spot, self.warmth, integrity, large);
            self.pieces.push(Rc::new(ruin));
        }
        Ok(())
    }

    /// `addClusterRuins`: a few small ruins around a large one.
    fn cluster(
        &mut self,
        random: &mut LegacyRandom,
        [px, _, pz]: Pos,
        turn: Rotation,
    ) -> Result<(), DataError> {
        let corner = turn.apply([15, 0, 15]);
        let corner = [px + corner[0], LAYOUT_Y, pz + corner[2]];
        let parent = BBox::around([px, LAYOUT_Y, pz], corner);
        let mut places = cluster_places(random, [px.min(corner[0]), pz.min(corner[2])]);
        let ruins = random.next_int_between_inclusive(4, 8);
        for _ in 0..ruins {
            if places.is_empty() {
                break;
            }
            let at = places.remove(java::index(
                random.next_int_bounded(java::count(places.len())),
            ));
            let turn = rotation(random);
            let end = turn.apply([5, 0, 6]);
            let next = BBox::around(at, [at[0] + end[0], at[1], at[2] + end[2]]);
            if !next.intersects(&parent) {
                self.add(random, at, turn, false)?;
            }
        }
        Ok(())
    }
}

/// `allPositions`: the eight places around the large ruin.
fn cluster_places(random: &mut LegacyRandom, [x, z]: [i32; 2]) -> Vec<Pos> {
    let spans: [[(i32, i32, i32); 2]; 8] = [
        [(-16, 1, 8), (16, 1, 7)],
        [(-16, 1, 8), (0, 1, 7)],
        [(-16, 1, 8), (-16, 4, 8)],
        [(0, 1, 7), (16, 1, 7)],
        [(0, 1, 7), (-16, 4, 6)],
        [(16, 1, 7), (16, 3, 8)],
        [(16, 1, 7), (0, 1, 7)],
        [(16, 1, 7), (-16, 4, 8)],
    ];
    spans
        .map(|[dx, dz]| {
            let mut draw = |(base, low, high)| base + random.next_int_between_inclusive(low, high);
            let dx = draw(dx);
            [x + dx, LAYOUT_Y, z + draw(dz)]
        })
        .into()
}

/// `OceanRuinStructure.generatePieces`.
fn ocean_ruin(
    ctx: &Context<'_>,
    random: &mut LegacyRandom,
    (cx, cz): (i32, i32),
    json: &Value,
) -> Result<Vec<Rc<dyn StructurePiece>>, DataError> {
    let at = [cx * 16, LAYOUT_Y, cz * 16];
    let turn = rotation(random);
    let probability = |key: &str| {
        json[key]
            .as_f64()
            .map(java::d2f)
            .ok_or_else(|| DataError::invalid(format!("ocean ruin: {key}")))
    };
    let warmth = match json["biome_temp"].as_str() {
        Some("cold") => Warmth::Cold,
        _ => Warmth::Warm,
    };
    let mut ruins = Ruins {
        ctx,
        warmth,
        pieces: Vec::new(),
    };
    let large = random.next_float() <= probability("large_probability")?;
    ruins.add(random, at, turn, large)?;
    if large && random.next_float() <= probability("cluster_probability")? {
        ruins.cluster(random, at, turn)?;
    }
    Ok(ruins.pieces)
}

/// The start of an ocean ruin or a shipwreck.
pub(super) fn start(
    ctx: &Context<'_>,
    def: &StructureDef,
    chunk: (i32, i32),
    random: &mut LegacyRandom,
) -> Result<Option<Made>, DataError> {
    let beached = def.json["is_beached"].as_bool() == Some(true);
    let surface = if beached {
        Surface::World
    } else {
        Surface::OceanFloor
    };
    if on_top(ctx, chunk, surface).is_none_or(|p| !ctx.biome_allows(p)) {
        return Ok(None);
    }
    let pieces = if def.kind == "shipwreck" {
        shipwreck(ctx, random, chunk, beached)?
    } else {
        ocean_ruin(ctx, random, chunk, &def.json)?
    };
    Ok(Some(Made {
        pieces,
        point: None,
        after_place: None,
    }))
}
