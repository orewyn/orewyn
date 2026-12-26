//! The block states that the engine knows, decoded from the block registry.

mod names;
mod props;
mod table;

use crate::vanilla::redstone::Direction;
use crate::vanilla::redstone::rail::RailShape;

pub(crate) use names::{HEADS, INSTRUMENTS};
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
    LightningRod,
    Lectern,
    /// A test block, which powers while its start has triggered.
    TestBlock,
    StructureBlock,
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
    NoteBlock,
    Bell,
    CopperBulb,
    TrappedChest,
    Air,
    Rail,
    /// Powered and activator rails.
    PoweredRail,
    DetectorRail,
    /// A dispenser or a dropper.
    Dispenser,
    Crafter,
    RedstoneOre,
    /// A wooden shelf.
    Shelf,
    Jukebox,
    BigDripleaf,
    DaylightDetector,
}

impl Kind {
    /// Whether the block gives a signal, of the blocks that the engine knows.
    ///
    /// Upgrade path: add them with their signal.
    pub(crate) fn is_signal_source(self) -> bool {
        !matches!(
            self,
            Self::Other
                | Self::Air
                | Self::NoteBlock
                | Self::Bell
                | Self::CopperBulb
                | Self::Hopper
                | Self::RedstoneOre
                | Self::Shelf
                | Self::Lamp
                | Self::Door { .. }
                | Self::Trapdoor { .. }
                | Self::Gate
                | Self::Tnt
                | Self::Tripwire
                | Self::Rail
                | Self::PoweredRail
                | Self::Dispenser
                | Self::BigDripleaf
        )
    }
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

/// The values of the `side_chain` property of a shelf, in the order of the codes.
pub(crate) const CHAIN: [&str; 4] = ["unconnected", "right", "center", "left"];

/// The values of the `tilt` property of a big dripleaf, in the order of the codes.
pub(crate) const TILT: [&str; 4] = ["none", "unstable", "partial", "full"];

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
    /// The pitch of a note block, 0 to 24.
    pub note: u8,
    /// The index of a note block's instrument in [`INSTRUMENTS`].
    pub instrument: u8,
    pub powered: bool,
    /// A hopper that no signal holds.
    pub enabled: bool,
    /// A dispenser or crafter that has seen its signal.
    pub triggered: bool,
    /// A crafter that shows a craft.
    pub crafting: bool,
    /// A shelf's part of a chain, the index of its value in [`CHAIN`].
    pub chain: u8,
    /// How far a big dripleaf has tilted, the index of its value in [`TILT`].
    pub tilt: u8,
    pub lit: bool,
    pub open: bool,
    pub locked: bool,
    pub subtract: bool,
    /// A daylight detector that gives its signal at night.
    pub inverted: bool,
    /// The `shape` of a rail.
    pub shape: RailShape,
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
            | Kind::TrappedChest
            | Kind::Target
            | Kind::DetectorRail => dir.is_some(),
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
