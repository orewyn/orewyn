//! Path types as a walking or flying mob sees them
//! (`getPathTypeStatic`, `getPathTypeOfMob` and `FlyNodeEvaluator.getPathType`).

use orewyn_shared::world::BlockPos;

use super::ctx::{Ctx, offset};
use super::{Mode, PathType, PathWorld};

impl<W: PathWorld + ?Sized> Ctx<'_, W> {
    /// The type of one cell, with the block below taken into account.
    fn cell_kind(&mut self, pos: BlockPos) -> PathType {
        let kind = self.block(pos).kind;
        if self.mover.mode == Mode::Fly {
            return self.fly_cell_kind(pos, kind);
        }
        if kind != PathType::Open || pos.y <= self.world.min_y() {
            return kind;
        }
        match self.block(offset(pos, 0, -1, 0)).kind {
            PathType::Open | PathType::Water | PathType::Lava | PathType::Walkable => {
                PathType::Open
            }
            PathType::Fire => PathType::Fire,
            PathType::Damaging => PathType::Damaging,
            PathType::Sticky => PathType::Sticky,
            PathType::PowderSnow => PathType::OnTopOfPowderSnow,
            PathType::DamageCautious => PathType::DamageCautious,
            PathType::DropDown => PathType::OnTopOfDropDown,
            _ => self.neighbour_kind(pos, PathType::Walkable),
        }
    }

    fn fly_cell_kind(&mut self, pos: BlockPos, mut kind: PathType) -> PathType {
        if kind == PathType::Open && pos.y > self.world.min_y() {
            let below = offset(pos, 0, -1, 0);
            kind = match self.block(below).kind {
                PathType::Fire | PathType::Lava => PathType::Fire,
                PathType::Damaging => PathType::Damaging,
                PathType::AvoidInAir => PathType::AvoidInAir,
                PathType::Fence if below != self.mob_pos() => PathType::Fence,
                PathType::Fence | PathType::Walkable | PathType::Open | PathType::Water => {
                    PathType::Open
                }
                _ => PathType::Walkable,
            };
        }
        if matches!(kind, PathType::Walkable | PathType::Open) {
            kind = self.neighbour_kind(pos, kind);
        }
        kind
    }

    /// `checkNeighbourBlocks`: danger or water next to the cell.
    fn neighbour_kind(&mut self, pos: BlockPos, fallback: PathType) -> PathType {
        // The hottest loop: record the box read once, not per block.
        self.s.read(offset(pos, -1, -1, -1));
        self.s.read(offset(pos, 1, 1, 1));
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    match self.world.block(offset(pos, dx, dy, dz)).kind {
                        PathType::Damaging => return PathType::DamagingInNeighbor,
                        PathType::Fire | PathType::Lava => return PathType::FireInNeighbor,
                        PathType::Water => return PathType::WaterBorder,
                        PathType::DamageCautious => return PathType::DamageCautious,
                        _ => {}
                    }
                }
            }
        }
        fallback
    }

    /// The set of cell types inside the mob's box at `pos`, as bits.
    // complexity: 26, from before the limit (#1446)
    fn kinds_in_box(&mut self, pos: BlockPos) -> u32 {
        let (width, height) = self.size;
        let mut set = 0u32;
        for dx in 0..width {
            for dy in 0..height {
                for dz in 0..width {
                    let mut kind = self.cell_kind(offset(pos, dx, dy, dz));
                    let doors = self.mover.can_pass_doors;
                    if kind == PathType::DoorWoodClosed && self.mover.can_open_doors && doors {
                        kind = PathType::WalkableDoor;
                    }
                    if kind == PathType::DoorOpen && !doors {
                        kind = PathType::Blocked;
                    }
                    if kind == PathType::Rail {
                        let at = self.mob_pos();
                        if self.cell_kind(at) != PathType::Rail
                            && self.cell_kind(offset(at, 0, -1, 0)) != PathType::Rail
                        {
                            kind = PathType::UnpassableRail;
                        }
                    }
                    set |= kind.bit();
                }
            }
        }
        set
    }

    /// `getPathTypeOfMob`: one type for the whole box.
    pub(super) fn kind_of_mob(&mut self, pos: BlockPos) -> PathType {
        let set = self.kinds_in_box(pos);
        let present = || PathType::ALL.into_iter().filter(|k| set & k.bit() != 0);
        if set.is_power_of_two() {
            return present().next().unwrap_or(PathType::Blocked);
        }
        for special in [PathType::Fence, PathType::UnpassableRail] {
            if set & special.bit() != 0 {
                return special;
            }
        }
        let mut worst = PathType::Blocked;
        let mut worst_malus = self.malus(worst);
        for kind in present() {
            let malus = self.malus(kind);
            if malus < 0.0 {
                return kind;
            }
            if malus >= worst_malus {
                (worst, worst_malus) = (kind, malus);
            }
        }
        let here = self.cell_kind(pos);
        if self.size.0 > 1 {
            let cap = self.malus(here) < worst_malus
                && self.malus(PathType::BigMobsCloseToDanger) < worst_malus;
            return if cap {
                PathType::BigMobsCloseToDanger
            } else {
                worst
            };
        }
        if here == PathType::Open && worst != PathType::Open && worst_malus == 0.0 {
            PathType::Open
        } else {
            worst
        }
    }
}
