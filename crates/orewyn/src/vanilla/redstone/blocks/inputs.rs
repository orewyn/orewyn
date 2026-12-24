//! Levers, buttons and pressure plates.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::TouchBox;

use crate::vanilla::redstone::state::{Face, Info, Kind, Prop};
use crate::vanilla::redstone::{
    BlockId, Direction, Entities, Flags, Host, Redstone, TickPriority, offset,
};

/// Where an entity presses a plate (`TOUCH_AABB`).
const PLATE: TouchBox = TouchBox {
    min: [0.0625, 0.0, 0.0625],
    max: [0.9375, 0.25, 0.9375],
};

/// The shape of a button (`ButtonBlock.getShape`), where an arrow holds it down. A pressed one
/// is half as deep.
fn button_box(i: &Info) -> TouchBox {
    let depth = if i.powered { 0.0625 } else { 0.125 };
    let (near, far) = (0.3125, 0.6875);
    let ([x0, x1], [y0, y1], [z0, z1]) = match (i.face, i.facing) {
        (Face::Floor | Face::Ceiling, facing) => {
            let (across, along) = ([near, far], [0.375, 0.625]);
            let y = if i.face == Face::Floor {
                [0.0, depth]
            } else {
                [1.0 - depth, 1.0]
            };
            if matches!(facing, Direction::East | Direction::West) {
                (along, y, across)
            } else {
                (across, y, along)
            }
        }
        (Face::Wall, facing) => {
            let (across, y) = ([near, far], [0.375, 0.625]);
            match facing {
                Direction::North => (across, y, [1.0 - depth, 1.0]),
                Direction::South => (across, y, [0.0, depth]),
                Direction::West => ([1.0 - depth, 1.0], y, across),
                _ => ([0.0, depth], y, across),
            }
        }
    };
    TouchBox {
        min: [x0, y0, z0],
        max: [x1, y1, z1],
    }
}

impl Redstone {
    /// A player uses the block (`useWithoutItem`). `facing` is where the player looks. False if
    /// nothing happened.
    pub fn use_block<H: Host>(&self, h: &mut H, pos: BlockPos, facing: Direction) -> bool {
        let state = h.state(pos);
        match self.table.info(state).kind {
            Kind::Wire => self.toggle_wire(h, pos, state),
            Kind::Repeater => self.cycle_repeater(h, pos, state),
            Kind::Comparator => self.toggle_comparator(h, pos, state),
            Kind::Lever => self.pull_lever(h, pos, state),
            Kind::Button { .. } => self.press_button(h, pos, state),
            Kind::Door { by_hand } | Kind::Trapdoor { by_hand } if by_hand => {
                self.toggle_open(h, pos, state)
            }
            Kind::Gate => self.toggle_gate(h, pos, state, facing),
            Kind::NoteBlock => self.tune(h, pos, state),
            Kind::DaylightDetector => self.invert_detector(h, pos, state),
            // ponytail: the click is not taken, so that a held block is placed as in vanilla,
            // but a held item that is no block is used too. Upgrade path: tell the click what
            // the hand holds.
            Kind::RedstoneOre => {
                self.light_ore(h, pos);
                false
            }
            _ => false,
        }
    }

    /// The notifications of a lever or button: around itself and around its support.
    pub(crate) fn notify_attached<H: Host>(h: &mut H, pos: BlockPos, i: &Info) {
        h.update_neighbors(pos, i.block);
        h.update_neighbors(offset(pos, i.attached().opposite()), i.block);
    }

    /// The notifications of a pressure plate: around itself and around the block below.
    pub(crate) fn notify_plate<H: Host>(h: &mut H, pos: BlockPos, block: BlockId) {
        h.update_neighbors(pos, block);
        h.update_neighbors(offset(pos, Direction::Down), block);
    }

    pub(crate) fn pull_lever<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) -> bool {
        let i = self.table.info(state);
        let new = self.table.with_bool(state, Prop::Powered, !i.powered);
        h.set_state(pos, new, Flags::ALL);
        Self::notify_attached(h, pos, &i);
        true
    }

    pub(crate) fn press_button<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) -> bool {
        let i = self.table.info(state);
        let Kind::Button { ticks, .. } = i.kind else {
            return false;
        };
        if i.powered {
            return false;
        }
        let new = self.table.with_bool(state, Prop::Powered, true);
        h.set_state(pos, new, Flags::ALL);
        Self::notify_attached(h, pos, &i);
        h.schedule_tick(pos, i.block, ticks, TickPriority::Normal);
        true
    }

    /// Only wooden buttons stay down, for an arrow that sticks in them.
    fn check_button<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        let Kind::Button { ticks, wooden } = i.kind else {
            return;
        };
        let down = wooden && h.entity_count(pos, button_box(&i), Entities::Arrows) > 0;
        if down != i.powered {
            let new = self.table.with_bool(state, Prop::Powered, down);
            h.set_state(pos, new, Flags::ALL);
            Self::notify_attached(h, pos, &i);
        }
        if down {
            h.schedule_tick(pos, i.block, ticks, TickPriority::Normal);
        }
    }

    pub(crate) fn button_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.table.info(state).powered {
            self.check_button(h, pos, state);
        }
    }

    pub(crate) fn button_entered<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        if matches!(i.kind, Kind::Button { wooden: true, .. }) && !i.powered {
            self.check_button(h, pos, state);
        }
    }

    fn plate_signal(&self, state: u32) -> u8 {
        let i = self.table.info(state);
        match i.kind {
            Kind::Plate { .. } if i.powered => 15,
            Kind::WeightedPlate { .. } => i.power,
            _ => 0,
        }
    }

    /// Reads the entities on the plate and applies the change.
    fn check_plate<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        let old = self.plate_signal(state);
        let (strength, stays) = match i.kind {
            Kind::Plate { wooden } => {
                let kind = if wooden {
                    Entities::All
                } else {
                    Entities::Living
                };
                (u8::from(h.entity_count(pos, PLATE, kind) > 0) * 15, 20)
            }
            Kind::WeightedPlate { max } => {
                let count = h.entity_count(pos, PLATE, Entities::All).min(max);
                let level = (count * 15).div_ceil(max);
                (u8::try_from(level).unwrap_or(15), 10)
            }
            _ => return,
        };
        if old != strength {
            let new = if matches!(i.kind, Kind::Plate { .. }) {
                self.table.with_bool(state, Prop::Powered, strength > 0)
            } else {
                self.table.with_power(state, strength)
            };
            h.set_state(pos, new, Flags::SHAPES);
            Self::notify_plate(h, pos, i.block);
        }
        if strength > 0 {
            h.schedule_tick(pos, i.block, stays, TickPriority::Normal);
        }
    }

    pub(crate) fn plate_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.plate_signal(state) > 0 {
            self.check_plate(h, pos, state);
        }
    }

    pub(crate) fn plate_entered<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.plate_signal(state) == 0 {
            self.check_plate(h, pos, state);
        }
    }
}
