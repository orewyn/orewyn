//! The support that attached blocks need. Losing it in a shape update turns them to air.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Info, Kind};
use crate::vanilla::redstone::{Direction, Host, Redstone, Support, offset};

impl Redstone {
    /// Whether the change in `dir` took the support of the block away. Dust and diodes check
    /// their own support in their own hooks.
    pub(crate) fn lost_support<H: Host>(h: &H, pos: BlockPos, i: &Info, dir: Direction) -> bool {
        let (towards, any_of): (Direction, &[Support]) = match i.kind {
            Kind::Torch => (Direction::Down, &[Support::Center]),
            Kind::WallTorch | Kind::TripwireHook => (i.facing.opposite(), &[Support::Full]),
            Kind::Lever | Kind::Button { .. } => (i.attached().opposite(), &[Support::Full]),
            Kind::Plate { .. } | Kind::WeightedPlate { .. } => {
                (Direction::Down, &[Support::Rigid, Support::Center])
            }
            Kind::Repeater | Kind::Comparator => (Direction::Down, &[Support::Rigid]),
            Kind::Door { .. } if !i.upper => (Direction::Down, &[Support::Full]),
            _ => return false,
        };
        let held = |&s: &Support| h.is_face_sturdy(offset(pos, towards), towards.opposite(), s);
        dir == towards && !any_of.iter().any(held)
    }
}
