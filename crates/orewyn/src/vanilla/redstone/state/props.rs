//! Where each property of a state sits among the states of its block. State IDs of a block are a
//! mixed radix number of its property values, so a property change is one addition.
//!
//! A value is a small number: 0 or 1 for a boolean, the number itself for a power or a delay,
//! and the discriminant of the engine's own type for the rest.

use orewyn_shared::world::BlockRegistry;

use super::{CHAIN, INSTRUMENTS, TILT};
use crate::vanilla::redstone::Direction;
use crate::vanilla::redstone::rail::RailShape;

/// The properties that the engine changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Prop {
    Power,
    Powered,
    Lit,
    Open,
    Locked,
    Mode,
    Half,
    Delay,
    North,
    East,
    South,
    West,
    Facing,
    Extended,
    Type,
    Short,
    Attached,
    Disarmed,
    Shape,
    Enabled,
    Note,
    Instrument,
    Triggered,
    Crafting,
    SideChain,
    Tilt,
    Inverted,
}

const NAMES: [(Prop, &str); 27] = [
    (Prop::Power, "power"),
    (Prop::Powered, "powered"),
    (Prop::Lit, "lit"),
    (Prop::Open, "open"),
    (Prop::Locked, "locked"),
    (Prop::Mode, "mode"),
    (Prop::Half, "half"),
    (Prop::Delay, "delay"),
    (Prop::North, "north"),
    (Prop::East, "east"),
    (Prop::South, "south"),
    (Prop::West, "west"),
    (Prop::Facing, "facing"),
    (Prop::Extended, "extended"),
    (Prop::Type, "type"),
    (Prop::Short, "short"),
    (Prop::Attached, "attached"),
    (Prop::Disarmed, "disarmed"),
    (Prop::Shape, "shape"),
    (Prop::Enabled, "enabled"),
    (Prop::Note, "note"),
    (Prop::Instrument, "instrument"),
    (Prop::Triggered, "triggered"),
    (Prop::Crafting, "crafting"),
    (Prop::SideChain, "side_chain"),
    (Prop::Tilt, "tilt"),
    (Prop::Inverted, "inverted"),
];

/// The values of one property fit in this many codes.
const CODES: usize = 32;

/// The number that stands for a `side_chain` value.
pub(super) fn chain_code(value: &str) -> u8 {
    let at = CHAIN.iter().position(|n| *n == value);
    at.and_then(|at| u8::try_from(at).ok()).unwrap_or(0)
}

/// The number that stands for a `tilt` value.
pub(super) fn tilt_code(value: &str) -> u8 {
    let at = TILT.iter().position(|n| *n == value);
    at.and_then(|at| u8::try_from(at).ok()).unwrap_or(0)
}

/// The number that stands for a property value.
fn code(prop: Prop, value: &str) -> u8 {
    if prop == Prop::Shape {
        return RailShape::from_name(value).map_or(0, |s| s as u8);
    }
    if prop == Prop::Facing {
        return Direction::from_name(value).map_or(0, |d| d as u8);
    }
    if prop == Prop::Instrument {
        let at = INSTRUMENTS.iter().position(|n| *n == value);
        return at.and_then(|at| u8::try_from(at).ok()).unwrap_or(0);
    }
    if prop == Prop::SideChain {
        return chain_code(value);
    }
    if prop == Prop::Tilt {
        return tilt_code(value);
    }
    match value {
        "true" | "subtract" | "upper" | "side" | "sticky" => 1,
        "up" => 2,
        other => other.parse().unwrap_or(0),
    }
}

#[derive(Debug, Clone)]
struct Radix {
    prop: Prop,
    stride: u32,
    /// The position of each code among the values, in the order of the state IDs.
    index: [Option<u8>; CODES],
}

/// The radices of one block.
#[derive(Debug, Clone, Default)]
pub(crate) struct Props(Vec<Radix>);

impl Props {
    /// Reads the radices of a block from its states, given in ID order.
    pub(crate) fn of(registry: &BlockRegistry, states: &[u32]) -> Self {
        let value = |id: u32, name: &str| {
            let state = registry.state(id)?;
            let found = state.pairs().find(|p| p.0 == name)?;
            Some(found.1)
        };
        let Some(&first) = states.first() else {
            return Self::default();
        };
        let mut radices = Vec::new();
        for (prop, name) in NAMES {
            let Some(base) = value(first, name) else {
                continue;
            };
            let Some(stride) = states.iter().position(|&s| value(s, name) != Some(base)) else {
                continue;
            };
            let mut index = [None; CODES];
            for (n, &s) in (0..).zip(states.iter().step_by(stride)) {
                let Some(v) = value(s, name) else { break };
                let Some(slot) = index.get_mut(usize::from(code(prop, v))) else {
                    break;
                };
                if slot.is_some() {
                    break;
                }
                *slot = Some(n);
            }
            let stride = u32::try_from(stride).unwrap_or(0);
            radices.push(Radix {
                prop,
                stride,
                index,
            });
        }
        Self(radices)
    }

    /// The state that differs from `id` in one property only. An unknown value keeps `id`.
    pub(crate) fn with(&self, id: u32, current: u8, prop: Prop, value: u8) -> u32 {
        let Some(radix) = self.0.iter().find(|r| r.prop == prop) else {
            return id;
        };
        let index = |c: u8| radix.index.get(usize::from(c)).copied().flatten();
        let (Some(from), Some(to)) = (index(current), index(value)) else {
            return id;
        };
        (id - u32::from(from) * radix.stride) + u32::from(to) * radix.stride
    }
}
