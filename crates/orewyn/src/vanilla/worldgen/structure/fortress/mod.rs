//! Nether fortresses (`NetherFortressPieces`): the layout in [`layout`], the blocks of the
//! bridges in [`bridge`], of the castle in [`castle`] and of its two large halls in
//! [`halls`].

mod bridge;
mod castle;
mod draw;
mod foot;
mod halls;
mod layout;
mod rooms;
mod weights;

pub(super) use layout::layout;

use orewyn_shared::world::structures::SavedPiece;
use orewyn_shared::world::{Compound, Tag};

use self::draw::Draw;
use super::coded::Frame;
use super::geom::BBox;
use super::piece::{Site, StructurePiece};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;

/// A piece type, with what the layout drew for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Start,
    BridgeStraight,
    BridgeCrossing,
    RoomCrossing,
    StairsRoom,
    MonsterThrone,
    Entrance,
    Corridor,
    Crossing,
    RightTurn { chest: bool },
    LeftTurn { chest: bool },
    CorridorStairs,
    Balcony,
    StalkRoom,
    EndFiller { seed: i32 },
}

impl Kind {
    /// The offset of the box from its foot, and its width, height and depth.
    const fn shape(self) -> ([i32; 3], [i32; 3]) {
        match self {
            Self::Start | Self::BridgeCrossing => ([-8, -3, 0], [19, 10, 19]),
            Self::BridgeStraight => ([-1, -3, 0], [5, 10, 19]),
            Self::RoomCrossing => ([-2, 0, 0], [7, 9, 7]),
            Self::StairsRoom => ([-2, 0, 0], [7, 11, 7]),
            Self::MonsterThrone => ([-2, 0, 0], [7, 8, 9]),
            Self::Entrance | Self::StalkRoom => ([-5, -3, 0], [13, 14, 13]),
            Self::Corridor | Self::Crossing | Self::RightTurn { .. } | Self::LeftTurn { .. } => {
                ([-1, 0, 0], [5, 7, 5])
            }
            Self::CorridorStairs => ([-1, -7, 0], [5, 14, 10]),
            Self::Balcony => ([-3, 0, 0], [9, 7, 9]),
            Self::EndFiller { .. } => ([-1, -3, 0], [5, 10, 8]),
        }
    }

    /// The `StructurePieceType` ID.
    const fn id(self) -> &'static str {
        match self {
            Self::BridgeStraight => "minecraft:nebs",
            // `StartPiece` is saved with the type of the crossing it extends.
            Self::Start | Self::BridgeCrossing => "minecraft:nebcr",
            Self::RoomCrossing => "minecraft:nerc",
            Self::StairsRoom => "minecraft:nesr",
            Self::MonsterThrone => "minecraft:nemt",
            Self::Entrance => "minecraft:nece",
            Self::Corridor => "minecraft:nesc",
            Self::Crossing => "minecraft:nescsc",
            Self::RightTurn { .. } => "minecraft:nescrt",
            Self::LeftTurn { .. } => "minecraft:nesclt",
            Self::CorridorStairs => "minecraft:neccs",
            Self::Balcony => "minecraft:nectb",
            Self::StalkRoom => "minecraft:necsr",
            Self::EndFiller { .. } => "minecraft:nebef",
        }
    }
}

#[derive(Debug)]
struct Piece {
    kind: Kind,
    frame: Frame,
}

impl StructurePiece for Piece {
    fn bounding_box(&self) -> BBox {
        self.frame.bbox()
    }

    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError> {
        let mut draw = Draw::new(&self.frame, ctx, site)?;
        match self.kind {
            Kind::Start | Kind::BridgeCrossing => bridge::crossing(&mut draw),
            Kind::BridgeStraight => bridge::straight(&mut draw),
            Kind::EndFiller { seed } => bridge::end_filler(&mut draw, seed),
            Kind::RoomCrossing => rooms::room_crossing(&mut draw),
            Kind::StairsRoom => rooms::stairs_room(&mut draw),
            Kind::MonsterThrone => rooms::monster_throne(&mut draw),
            Kind::Corridor => castle::corridor(&mut draw),
            Kind::Crossing => castle::crossing(&mut draw),
            Kind::RightTurn { chest } => castle::right_turn(&mut draw, chest),
            Kind::LeftTurn { chest } => castle::left_turn(&mut draw, chest),
            Kind::CorridorStairs => castle::stairs(&mut draw),
            Kind::Balcony => castle::balcony(&mut draw),
            Kind::Entrance => halls::entrance(&mut draw),
            Kind::StalkRoom => halls::stalk_room(&mut draw),
        }
        Ok(())
    }

    fn save(&self) -> Option<SavedPiece> {
        // Vanilla clears `Chest` and sets `Mob` once the block is placed. A saved piece
        // here is as the layout made it.
        let mut data = Compound::default();
        match self.kind {
            Kind::EndFiller { seed } => {
                data.insert("Seed".into(), Tag::Int(seed));
            }
            Kind::RightTurn { chest } | Kind::LeftTurn { chest } => {
                data.insert("Chest".into(), Tag::Byte(i8::from(chest)));
            }
            Kind::MonsterThrone => {
                data.insert("Mob".into(), Tag::Byte(0));
            }
            _ => {}
        }
        Some(SavedPiece::Coded(self.frame.saved(self.kind.id(), data)))
    }
}
