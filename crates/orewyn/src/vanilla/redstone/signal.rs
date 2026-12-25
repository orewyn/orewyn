//! Signal strength and power queries, as vanilla's `SignalGetter` answers them. A direction
//! argument points from the block that asks to the block that is asked.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Info, Kind};
use crate::vanilla::redstone::{Direction, Host, Redstone, offset};

/// Whether dust gives power. It does not while dust reads the power around itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wires {
    /// Dust is a signal source.
    Signal,
    /// Dust gives nothing.
    Silent,
}

impl Redstone {
    /// The weak signal that the block at `pos` gives by itself (`BlockState.getSignal`).
    fn emitted<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        state: u32,
        dir: Direction,
        wires: Wires,
    ) -> u8 {
        let i = self.table.info(state);
        match i.kind {
            Kind::Wire => self.wire_signal(h, pos, state, dir, wires),
            Kind::Torch if dir == Direction::Up => 0,
            Kind::WallTorch if dir == i.facing => 0,
            Kind::Repeater | Kind::Comparator | Kind::Observer if dir != i.facing => 0,
            _ => Self::own_signal(h, pos, &i),
        }
    }

    /// The signal of a source with no regard to direction (`getOwnSignal`).
    pub(crate) fn own_signal<H: Host>(h: &H, pos: BlockPos, i: &Info) -> u8 {
        match i.kind {
            Kind::RedstoneBlock => 15,
            Kind::TestBlock if h.test_powered(pos) => 15,
            Kind::Torch | Kind::WallTorch if i.lit => 15,
            Kind::Repeater
            | Kind::Lever
            | Kind::Button { .. }
            | Kind::Plate { .. }
            | Kind::TripwireHook
            | Kind::Observer
            | Kind::DetectorRail
            | Kind::LightningRod
            | Kind::Lectern
                if i.powered =>
            {
                15
            }
            Kind::Comparator if i.powered => h.comparator_output(pos),
            Kind::Wire | Kind::WeightedPlate { .. } | Kind::Target | Kind::DaylightDetector => {
                i.power
            }
            Kind::TrappedChest => u8::try_from(h.openers(pos).min(15)).unwrap_or(15),
            Kind::Jukebox if h.playing(pos) => 15,
            _ => 0,
        }
    }

    /// The strong signal of the block at `pos` towards `dir` (`getDirectSignal`), which is what
    /// passes through a conductor.
    #[must_use]
    pub fn direct_signal<H: Host>(&self, h: &H, pos: BlockPos, dir: Direction, wires: Wires) -> u8 {
        self.strong(h, pos, h.state(pos), dir, wires)
    }

    fn strong<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        state: u32,
        dir: Direction,
        wires: Wires,
    ) -> u8 {
        let i = self.table.info(state);
        let through = match i.kind {
            Kind::Wire | Kind::Repeater | Kind::Comparator | Kind::Observer => true,
            Kind::Torch | Kind::WallTorch => dir == Direction::Down,
            Kind::Lever | Kind::Button { .. } => dir == i.attached(),
            Kind::Plate { .. }
            | Kind::WeightedPlate { .. }
            | Kind::TrappedChest
            | Kind::DetectorRail
            | Kind::Lectern => dir == Direction::Up,
            Kind::TripwireHook | Kind::LightningRod => dir == i.facing,
            _ => false,
        };
        if through {
            self.emitted(h, pos, state, dir, wires)
        } else {
            0
        }
    }

    /// The strongest strong signal into `pos` (`getDirectSignalTo`).
    #[must_use]
    pub fn direct_signal_to<H: Host>(&self, h: &H, pos: BlockPos, wires: Wires) -> u8 {
        use Direction::{Down, East, North, South, Up, West};
        let mut best = 0;
        for dir in [Down, Up, North, South, West, East] {
            best = best.max(self.direct_signal(h, offset(pos, dir), dir, wires));
            if best >= 15 {
                break;
            }
        }
        best
    }

    /// The signal that the block at `pos` gives towards `dir`, its own or conducted
    /// (`getSignal`).
    #[must_use]
    pub fn signal<H: Host>(&self, h: &H, pos: BlockPos, dir: Direction, wires: Wires) -> u8 {
        let state = h.state(pos);
        let own = self.emitted(h, pos, state, dir, wires);
        if h.is_conductor(pos, state) {
            own.max(self.direct_signal_to(h, pos, wires))
        } else {
            own
        }
    }

    /// The strongest signal from the six neighbours (`getBestNeighborSignal`).
    #[must_use]
    pub fn best_neighbor_signal<H: Host>(&self, h: &H, pos: BlockPos, wires: Wires) -> u8 {
        let mut best = 0;
        for dir in Direction::ALL {
            best = best.max(self.signal(h, offset(pos, dir), dir, wires));
            if best >= 15 {
                return 15;
            }
        }
        best
    }

    /// Whether any neighbour powers `pos` (`hasNeighborSignal`).
    #[must_use]
    pub fn has_neighbor_signal<H: Host>(&self, h: &H, pos: BlockPos) -> bool {
        Direction::ALL
            .iter()
            .any(|&d| self.signal(h, offset(pos, d), d, Wires::Signal) > 0)
    }

    /// Quasi-connectivity: the test of pistons, droppers and dispensers, which also count the
    /// power of the block above them.
    #[must_use]
    pub fn has_quasi_signal<H: Host>(&self, h: &H, pos: BlockPos) -> bool {
        self.has_neighbor_signal(h, pos) || self.has_neighbor_signal(h, offset(pos, Direction::Up))
    }

    /// The signal into the side of a diode (`getControlInputSignal`).
    pub(crate) fn side_input<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        dir: Direction,
        diodes_only: bool,
    ) -> u8 {
        let state = h.state(pos);
        let i = self.table.info(state);
        match i.kind {
            _ if diodes_only && !i.is_diode() => 0,
            Kind::RedstoneBlock if !diodes_only => 15,
            Kind::Wire => i.power,
            Kind::Other
            | Kind::Air
            | Kind::NoteBlock
            | Kind::Bell
            | Kind::CopperBulb
            | Kind::Hopper
            | Kind::RedstoneOre
            | Kind::Rail
            | Kind::PoweredRail
            | Kind::Lamp
            | Kind::Tnt
            | Kind::Tripwire
            | Kind::Gate
            | Kind::Piston { .. }
            | Kind::PistonHead
            | Kind::MovingPiston
            | Kind::Slime
            | Kind::Honey
            | Kind::Door { .. }
            | Kind::Trapdoor { .. } => 0,
            _ => self.strong(h, pos, state, dir, Wires::Signal),
        }
    }
}
