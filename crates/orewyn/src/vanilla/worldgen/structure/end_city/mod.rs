//! `EndCityPieces`: the towers, bridges and ship of an end city.

mod sections;

use std::rc::Rc;

use orewyn_shared::world::{Compound, Tag};

use self::sections::{Builder, Part, Parts, Section};
use super::geom::{Direction, Pos, Rotation};
use super::library::Library;
use super::piece::{Site, StructurePiece};
use super::turn::Mirror;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::StructureEntity;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::template_piece::{TemplatePiece, TemplateType};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

const LOOT: &str = "minecraft:chests/end_city_treasure";

/// `startHouseTower`: the pieces of the city whose first floor starts at `origin`.
pub(super) fn layout(
    library: &Library,
    origin: Pos,
    rotation: Rotation,
    random: LegacyRandom,
) -> Result<Vec<Rc<dyn StructurePiece>>, DataError> {
    let mut builder = Builder {
        library,
        random,
        ship: false,
    };
    let mut parts = Parts::new();
    let base = builder.part("base_floor", origin, rotation, true)?;
    parts.push(base);
    let second = ("second_floor_1", rotation, false);
    let mut last = builder.add(&mut parts, &base, [-1, 0, -1], second)?;
    let third = ("third_floor_1", rotation, false);
    last = builder.add(&mut parts, &last, [-1, 4, -1], third)?;
    let roof = ("third_roof", rotation, true);
    last = builder.add(&mut parts, &last, [-1, 8, -1], roof)?;
    builder.section(Section::Tower, 1, (&last, [0; 3]), &mut parts)?;
    Ok(parts.into_iter().map(piece).collect())
}

fn piece(p: Part) -> Rc<dyn StructurePiece> {
    Rc::new(TemplatePiece {
        folder: "end_city",
        name: p.name.to_owned(),
        position: p.position,
        rotation: p.rotation,
        mirror: Mirror::None,
        ignore: if p.overwrite {
            &["minecraft:structure_block"]
        } else {
            &["minecraft:air", "minecraft:structure_block"]
        },
        depth: p.depth,
        bbox: p.bbox,
        kind: Rc::new(EndCity {
            overwrite: p.overwrite,
        }),
    })
}

#[derive(Debug)]
struct EndCity {
    overwrite: bool,
}

impl TemplateType for EndCity {
    fn id(&self) -> &'static str {
        "minecraft:ecp"
    }

    fn save(&self, piece: &TemplatePiece, data: &mut Compound) {
        let turn = piece.rotation.saved_name().to_owned();
        data.insert("Rot".to_owned(), Tag::String(turn));
        data.insert("OW".to_owned(), Tag::Byte(i8::from(self.overwrite)));
    }

    // ponytail: the shulkers of `Sentry` markers are a mob, which orewyn does not have yet.
    // They go here with it (issue 224).
    fn marker(&self, ctx: &mut Ctx<'_>, site: &Site, piece: &TemplatePiece, name: &str, at: Pos) {
        if name.starts_with("Elytra") && site.chunk_box.contains(at) {
            ctx.region.add_entity(StructureEntity::ItemFrame {
                block: at,
                facing: piece.rotation.turn(Direction::South) as u8,
                item: "minecraft:elytra",
            });
        }
        let [x, y, z] = [at[0], at[1] - 1, at[2]];
        if name.starts_with("Chest")
            && site.chunk_box.contains([x, y, z])
            && ctx.region.block_entity(x, y, z).is_some()
        {
            let seed = ctx.random.next_long();
            ctx.region.set_loot([x, y, z], LOOT, seed);
        }
    }
}
