//! The pieces of a stronghold as the piece interface sees them.

use orewyn_shared::world::structures::SavedPiece;
use orewyn_shared::world::{Compound, Tag};

use super::door::{Door, SmoothStone};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::structure::coded::{BoxSpec, Brush, Frame};
use crate::vanilla::worldgen::structure::geom::{BBox, Pos};
use crate::vanilla::worldgen::structure::piece::{Site, StructurePiece};

/// Which `StrongholdPiece` it is, with what it drew when it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// `StartPiece`, a `StairsDown` that imposes the five crossing.
    Start,
    Stairs,
    Straight {
        left: bool,
        right: bool,
    },
    Prison,
    LeftTurn,
    RightTurn,
    Room {
        furniture: i32,
    },
    StraightStairs,
    Crossing {
        left_low: bool,
        left_high: bool,
        right_low: bool,
        right_high: bool,
    },
    ChestCorridor,
    Library {
        tall: bool,
    },
    Portal,
    Filler {
        steps: i32,
    },
}

/// `StrongholdPiece`.
#[derive(Debug)]
pub(super) struct Piece {
    pub(super) frame: Frame,
    pub(super) kind: Kind,
    /// The door it is entered through.
    pub(super) door: Door,
}

impl Piece {
    fn data(&self) -> (&'static str, Compound) {
        let flag = |on: bool| Tag::Byte(i8::from(on));
        let mut data = Compound::from([("EntryDoor".into(), Tag::String(self.door.name().into()))]);
        let mut put = |key: &str, value: Tag| data.insert(key.into(), value);
        let id = match self.kind {
            Kind::Start | Kind::Stairs => {
                put("Source", flag(self.kind == Kind::Start));
                if self.kind == Kind::Start {
                    "minecraft:shstart"
                } else {
                    "minecraft:shsd"
                }
            }
            Kind::Straight { left, right } => {
                put("Left", flag(left));
                put("Right", flag(right));
                "minecraft:shs"
            }
            Kind::Prison => "minecraft:shph",
            Kind::LeftTurn => "minecraft:shlt",
            Kind::RightTurn => "minecraft:shrt",
            Kind::Room { furniture } => {
                put("Type", Tag::Int(furniture));
                "minecraft:shrc"
            }
            Kind::StraightStairs => "minecraft:shssd",
            Kind::Crossing {
                left_low,
                left_high,
                right_low,
                right_high,
            } => {
                put("leftLow", flag(left_low));
                put("leftHigh", flag(left_high));
                put("rightLow", flag(right_low));
                put("rightHigh", flag(right_high));
                "minecraft:sh5c"
            }
            // The flags of the chest and the spawner are set once they are placed; vanilla
            // never looks at them again in a chunk that is already decorated.
            Kind::ChestCorridor => {
                put("Chest", flag(false));
                "minecraft:shcc"
            }
            Kind::Library { tall } => {
                put("Tall", flag(tall));
                "minecraft:shli"
            }
            Kind::Portal => {
                put("Mob", flag(false));
                "minecraft:shpr"
            }
            Kind::Filler { steps } => {
                put("Steps", Tag::Int(steps));
                "minecraft:shfc"
            }
        };
        (id, data)
    }

    /// `generateBox` of the whole room with stone bricks of the selector.
    pub(super) fn shell(&self, brush: &mut Brush<'_, '_, '_>, size: Pos, skip_air: bool) {
        self.stone(brush, [0, 0, 0], size, skip_air);
    }

    /// `generateBox` with [`SmoothStone`].
    pub(super) fn stone(&self, brush: &mut Brush<'_, '_, '_>, min: Pos, max: Pos, skip_air: bool) {
        let mut selector = SmoothStone::new(brush);
        let spec = BoxSpec(min, max);
        self.frame
            .select_box(brush.ctx, brush.site, spec, &mut selector, skip_air);
    }
}

impl StructurePiece for Piece {
    fn bounding_box(&self) -> BBox {
        self.frame.bbox()
    }

    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError> {
        let brush = &mut Brush {
            frame: &self.frame,
            ctx,
            site,
        };
        match self.kind {
            Kind::Start | Kind::Stairs => self.stairs_down(brush),
            Kind::Straight { left, right } => self.straight(brush, left, right),
            Kind::Prison => self.prison(brush),
            Kind::LeftTurn => self.turn(brush, true),
            Kind::RightTurn => self.turn(brush, false),
            Kind::Room { furniture } => self.room(brush, furniture),
            Kind::StraightStairs => self.straight_stairs(brush),
            Kind::Crossing {
                left_low,
                left_high,
                right_low,
                right_high,
            } => self.five_crossing(brush, [left_low, left_high, right_low, right_high]),
            Kind::ChestCorridor => self.chest_corridor(brush),
            Kind::Library { tall } => self.library(brush, tall),
            Kind::Portal => self.portal(brush),
            Kind::Filler { steps } => filler(brush, steps),
        }
        Ok(())
    }

    fn save(&self) -> Option<SavedPiece> {
        let (id, data) = self.data();
        Some(SavedPiece::Coded(self.frame.saved(id, data)))
    }
}

fn filler(brush: &mut Brush<'_, '_, '_>, steps: i32) {
    let brick = brush.state("minecraft:stone_bricks", &[]);
    let air = brush.state("minecraft:cave_air", &[]);
    for z in 0..steps {
        for x in 0..=4 {
            brush.set(brick, [x, 0, z]);
        }
        for y in 1..=3 {
            for x in 0..=4 {
                let wall = x == 0 || x == 4;
                brush.set(if wall { brick } else { air }, [x, y, z]);
            }
        }
        for x in 0..=4 {
            brush.set(brick, [x, 4, z]);
        }
    }
}
