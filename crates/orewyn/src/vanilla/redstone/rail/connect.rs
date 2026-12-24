//! How a rail takes its shape from the rails around it and turns them towards itself, as
//! vanilla's `RailState` does.

use orewyn_shared::world::BlockPos;

use super::RailShape;
use crate::vanilla::redstone::state::Kind;
use crate::vanilla::redstone::{Direction, Flags, Host, Redstone, offset};

/// The rails in the four horizontal directions, by whether a rail leads there.
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_excessive_bools, reason = "one side each")]
struct Sides {
    north: bool,
    south: bool,
    west: bool,
    east: bool,
}

impl Sides {
    /// The straight shape that fits, if only one axis is taken or both are.
    fn north_south(self) -> bool {
        self.north || self.south
    }

    fn east_west(self) -> bool {
        self.west || self.east
    }

    /// The curve of each corner that has both its sides, as south-east, south-west,
    /// north-west and north-east.
    fn corners(self) -> [(bool, RailShape); 4] {
        [
            (self.south && self.east, RailShape::SouthEast),
            (self.south && self.west, RailShape::SouthWest),
            (self.north && self.west, RailShape::NorthWest),
            (self.north && self.east, RailShape::NorthEast),
        ]
    }

    /// The one curve whose sides are taken while the two others are free.
    fn only_corner(self) -> Option<RailShape> {
        let count = [self.north, self.south, self.west, self.east]
            .iter()
            .filter(|s| **s)
            .count();
        let corner = self.corners().into_iter().find(|(fits, _)| *fits);
        corner.filter(|_| count == 2).map(|(_, shape)| shape)
    }

    /// Of three or four sides, the curve that the signal picks.
    fn switched(self, powered: bool) -> Option<RailShape> {
        let [se, sw, nw, ne] = self.corners();
        let order = if powered {
            [se, sw, ne, nw]
        } else {
            [nw, ne, sw, se]
        };
        order.iter().rev().find(|(fits, _)| *fits).map(|c| c.1)
    }
}

/// One rail and where it leads.
#[derive(Debug)]
pub(crate) struct Rail {
    pos: BlockPos,
    state: u32,
    straight: bool,
    connections: Vec<BlockPos>,
}

fn same_column(a: BlockPos, b: BlockPos) -> bool {
    a.x == b.x && a.z == b.z
}

impl Redstone {
    pub(crate) fn is_rail(&self, state: u32) -> bool {
        matches!(
            self.table.info(state).kind,
            Kind::Rail | Kind::PoweredRail | Kind::DetectorRail
        )
    }

    /// The rail that `pos` holds in its current state.
    pub(crate) fn rail<H: Host>(&self, h: &H, pos: BlockPos) -> Rail {
        let state = h.state(pos);
        let i = self.table.info(state);
        Rail {
            pos,
            state,
            straight: i.kind != Kind::Rail,
            connections: i.shape.connections(pos).to_vec(),
        }
    }

    /// The rail at `pos`, above it or below it.
    fn rail_near<H: Host>(&self, h: &H, pos: BlockPos) -> Option<Rail> {
        [
            pos,
            offset(pos, Direction::Up),
            offset(pos, Direction::Down),
        ]
        .into_iter()
        .find(|p| self.is_rail(h.state(*p)))
        .map(|p| self.rail(h, p))
    }

    /// How many sides have a rail (`countPotentialConnections`).
    pub(crate) fn potential_connections<H: Host>(&self, h: &H, pos: BlockPos) -> usize {
        Direction::HORIZONTAL
            .iter()
            .filter(|d| self.rail_near(h, offset(pos, **d)).is_some())
            .count()
    }

    /// Drops the connections that are not returned.
    fn remove_soft_connections<H: Host>(&self, h: &H, rail: &mut Rail) {
        let pos = rail.pos;
        rail.connections = rail
            .connections
            .iter()
            .filter_map(|c| self.rail_near(h, *c))
            .filter(|other| other.connections.iter().any(|c| same_column(*c, pos)))
            .map(|other| other.pos)
            .collect();
    }

    /// Whether the rail beside `pos` in `dir` leads here or has an end free.
    fn has_neighbor_rail<H: Host>(&self, h: &H, pos: BlockPos, dir: Direction) -> bool {
        self.rail_near(h, offset(pos, dir)).is_some_and(|mut r| {
            self.remove_soft_connections(h, &mut r);
            r.connections.len() != 2 || r.connections.iter().any(|c| same_column(*c, pos))
        })
    }

    /// `shape`, made to climb if the rail that it leads to is one block higher.
    fn climbing<H: Host>(&self, h: &H, pos: BlockPos, shape: RailShape) -> RailShape {
        let raised = |d| self.is_rail(h.state(offset(offset(pos, d), Direction::Up)));
        let (ends, up) = match shape {
            RailShape::NorthSouth => (
                [Direction::North, Direction::South],
                [RailShape::AscendingNorth, RailShape::AscendingSouth],
            ),
            RailShape::EastWest => (
                [Direction::East, Direction::West],
                [RailShape::AscendingEast, RailShape::AscendingWest],
            ),
            _ => return shape,
        };
        // The second end wins, as vanilla asks it last.
        ends.into_iter()
            .zip(up)
            .rev()
            .find(|(d, _)| raised(*d))
            .map_or(shape, |(_, s)| s)
    }

    /// Takes the shape that the rails around give, sets it and turns those rails towards this
    /// one (`RailState.place`). Returns the state at the end.
    pub(crate) fn place_rail<H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        powered: bool,
        first: bool,
    ) -> u32 {
        let mut rail = self.rail(h, pos);
        let old = self.table.info(rail.state).shape;
        let sides = Sides {
            north: self.has_neighbor_rail(h, pos, Direction::North),
            south: self.has_neighbor_rail(h, pos, Direction::South),
            west: self.has_neighbor_rail(h, pos, Direction::West),
            east: self.has_neighbor_rail(h, pos, Direction::East),
        };
        let shape = if rail.straight {
            match (sides.north_south(), sides.east_west()) {
                (true, false) => RailShape::NorthSouth,
                (false, true) => RailShape::EastWest,
                _ => old,
            }
        } else {
            sides.only_corner().unwrap_or_else(|| {
                match (sides.north_south(), sides.east_west()) {
                    (true, false) => RailShape::NorthSouth,
                    (false, true) => RailShape::EastWest,
                    // Both axes or none: the old shape, unless the signal picks a curve.
                    _ => sides.switched(powered).unwrap_or(old),
                }
            })
        };
        let shape = self.climbing(h, pos, shape);
        rail.connections = shape.connections(pos).to_vec();
        rail.state = self.table.with_shape(rail.state, shape);
        if first || h.state(pos) != rail.state {
            h.set_state(pos, rail.state, Flags::NeighborsAndShapes);
            self.turn_towards(h, &rail);
        }
        rail.state
    }

    /// Connects each rail that `rail` leads to back to it.
    fn turn_towards<H: Host>(&self, h: &mut H, rail: &Rail) {
        for &at in &rail.connections {
            let Some(mut other) = self.rail_near(h, at) else {
                continue;
            };
            self.remove_soft_connections(h, &mut other);
            let joined = other.connections.iter().any(|c| same_column(*c, rail.pos));
            if joined || other.connections.len() != 2 {
                self.connect(h, other, rail.pos);
            }
        }
    }

    /// Gives `rail` the shape that joins what it leads to and `to` (`RailState.connectTo`).
    fn connect<H: Host>(&self, h: &mut H, mut rail: Rail, to: BlockPos) {
        rail.connections.push(to);
        let has = |d| {
            let side = offset(rail.pos, d);
            rail.connections.iter().any(|c| same_column(*c, side))
        };
        let sides = Sides {
            north: has(Direction::North),
            south: has(Direction::South),
            west: has(Direction::West),
            east: has(Direction::East),
        };
        let straight = if sides.east_west() {
            Some(RailShape::EastWest)
        } else {
            sides.north_south().then_some(RailShape::NorthSouth)
        };
        let curve = sides.only_corner().filter(|_| !rail.straight);
        let shape = curve.or(straight).unwrap_or_default();
        let shape = self.climbing(h, rail.pos, shape);
        let state = self.table.with_shape(rail.state, shape);
        h.set_state(rail.pos, state, Flags::NeighborsAndShapes);
    }
}
