//! The block states that the engine knows, decoded from the block registry.

mod props;
mod table;

use crate::vanilla::redstone::Direction;

pub(crate) use props::{Prop, Props};
pub(crate) use table::Table;

/// A block of the registry, as an index of [`orewyn_shared::world::BlockRegistry::block_names`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlockId(pub u32);

/// What the engine does with a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Other,
    Hopper,
    RedstoneBlock,
    Wire,
    Torch,
    WallTorch,
    Repeater,
    Comparator,
    Lever,
    Button {
        ticks: u32,
        wooden: bool,
    },
    Plate {
        wooden: bool,
    },
    WeightedPlate {
        max: u32,
    },
    Lamp,
    Door {
        by_hand: bool,
    },
    Trapdoor {
        by_hand: bool,
    },
    Gate,
    Tnt,
    Piston {
        sticky: bool,
    },
    PistonHead,
    MovingPiston,
    Slime,
    Honey,
    Tripwire,
    TripwireHook,
    Target,
    Observer,
    /// A dispenser or a dropper.
    Dispenser,
    Crafter,
}

/// The side of a face-attached block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Face {
    Floor,
    #[default]
    Wall,
    Ceiling,
}

/// The connection of a wire on one side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Side {
    #[default]
    None,
    /// Vanilla's `side`.
    Flat,
    Up,
}

/// One decoded state.
#[derive(Debug, Clone, Copy)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one field for each boolean property of a block state"
)]
pub(crate) struct Info {
    pub kind: Kind,
    pub block: BlockId,
    pub facing: Direction,
    pub face: Face,
    pub upper: bool,
    /// A tripwire or its hook that is part of a complete line.
    pub attached: bool,
    /// A tripwire that shears cut.
    pub disarmed: bool,
    /// Wire, weighted plate and target power.
    pub power: u8,
    /// Repeater delay setting, 1 to 4.
    pub delay: u8,
    pub powered: bool,
    /// A hopper that no signal holds.
    pub enabled: bool,
    /// A dispenser or crafter that has seen its signal.
    pub triggered: bool,
    /// A crafter that shows a craft.
    pub crafting: bool,
    pub lit: bool,
    pub open: bool,
    pub locked: bool,
    pub subtract: bool,
    pub extended: bool,
    /// A piston head or moving piston of a sticky piston.
    pub sticky: bool,
    /// A piston head with the short arm.
    pub short: bool,
    /// Wire and tripwire connections, in the order of [`Direction::HORIZONTAL`].
    pub sides: [Side; 4],
}

impl Info {
    pub(crate) fn side(&self, dir: Direction) -> Side {
        Direction::HORIZONTAL
            .iter()
            .position(|d| *d == dir)
            .and_then(|i| self.sides.get(i).copied())
            .unwrap_or_default()
    }

    pub(crate) fn is_diode(&self) -> bool {
        matches!(self.kind, Kind::Repeater | Kind::Comparator)
    }

    /// Whether dust connects to it from `dir`, or with no direction for a diagonal.
    pub(crate) fn connects_wire(&self, dir: Option<Direction>) -> bool {
        match self.kind {
            Kind::Wire => true,
            Kind::Repeater => dir.is_some_and(|d| d.same_axis(self.facing)),
            // Only its back gives a signal.
            Kind::Observer => dir == Some(self.facing),
            Kind::RedstoneBlock
            | Kind::Torch
            | Kind::WallTorch
            | Kind::Comparator
            | Kind::Lever
            | Kind::Button { .. }
            | Kind::Plate { .. }
            | Kind::WeightedPlate { .. }
            | Kind::TripwireHook
            | Kind::Target => dir.is_some(),
            _ => false,
        }
    }

    /// The direction from the support of a lever or button to the block.
    pub(crate) fn attached(&self) -> Direction {
        match self.face {
            Face::Floor => Direction::Up,
            Face::Ceiling => Direction::Down,
            Face::Wall => self.facing,
        }
    }
}
