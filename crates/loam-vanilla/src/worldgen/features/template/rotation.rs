//! `Rotation`: the four turns of a template about the Y axis.

use crate::worldgen::features::registry::{State, StateRegistry};

/// A `Rotation`, in Java's declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::worldgen::features) enum Rotation {
    None,
    Clockwise90,
    Half,
    CounterClockwise90,
}

impl Rotation {
    /// `Rotation.values()`.
    pub(in crate::worldgen::features) const ALL: [Self; 4] = [
        Self::None,
        Self::Clockwise90,
        Self::Half,
        Self::CounterClockwise90,
    ];

    /// `StructureTemplate.transform` without a mirror, about the origin.
    pub(in crate::worldgen::features) fn apply(self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        match self {
            Self::None => [x, y, z],
            Self::Clockwise90 => [-z, y, x],
            Self::Half => [-x, y, -z],
            Self::CounterClockwise90 => [z, y, -x],
        }
    }

    /// The size of a box of `size` after the turn.
    pub(in crate::worldgen::features) fn size(self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        match self {
            Self::Clockwise90 | Self::CounterClockwise90 => [z, y, x],
            Self::None | Self::Half => [x, y, z],
        }
    }

    /// `BlockState.rotate` for the blocks of the feature templates, which turn only their axis.
    ///
    /// ponytail: stairs, doors and other blocks with a facing need their rotation added here
    /// before a template that holds them can be placed.
    pub(super) fn state(self, registry: &StateRegistry, state: State) -> State {
        if matches!(self, Self::None | Self::Half) {
            return state;
        }
        match registry.get(state, "axis") {
            Some("x") => registry.with(state, "axis", "z"),
            Some("z") => registry.with(state, "axis", "x"),
            _ => state,
        }
    }
}
