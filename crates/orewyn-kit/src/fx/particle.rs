//! What a particle looks like: its vanilla name and options.

use alloc::borrow::Cow;

use super::Color;
use crate::geom::Vec3;

/// The options of a particle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub enum Data {
    /// No options: `flame`, `end_rod`, `heart` and most others.
    #[default]
    None,
    /// `dust`: a colour and a size from 0.01 to 4.
    Dust {
        /// The colour.
        color: Color,
        /// The size.
        scale: f32,
    },
    /// `dust_color_transition`: a dust that fades from one colour to another.
    Transition {
        /// The first colour.
        from: Color,
        /// The last colour.
        to: Color,
        /// The size.
        scale: f32,
    },
    /// `entity_effect`, `flash`, `tinted_leaves`: a colour and an opacity.
    Tint {
        /// The colour.
        color: Color,
        /// The opacity.
        alpha: u8,
    },
    /// `effect`, `instant_effect`: a colour and a strength.
    Spell {
        /// The colour.
        color: Color,
        /// The strength.
        power: f32,
    },
    /// `block`, `block_marker`, `falling_dust`, `dust_pillar`,
    /// `block_crumble`: a block state ID (`ctx.block_state`).
    Block(u32),
    /// `dragon_breath` (power), `sculk_charge` (roll).
    Amount(f32),
    /// `shriek`: ticks before it shows.
    Delay(u32),
    /// `trail`: flies to `target` and lives for `ticks` (at least 1).
    Trail {
        /// Where it goes, in the same space as the points.
        target: Vec3,
        /// The colour.
        color: Color,
        /// How long it lives.
        ticks: u32,
    },
}

/// A particle: a vanilla name without `minecraft:`, its options, and whether
/// clients show it from far away.
#[derive(Debug, Clone, PartialEq)]
pub struct Particle {
    /// The vanilla name, such as `flame`.
    pub name: Cow<'static, str>,
    /// The options; they must be the ones the name takes.
    pub data: Data,
    /// Show it beyond 32 blocks and when the client's particle setting is low.
    pub force: bool,
}

impl Particle {
    /// A particle with no options.
    #[must_use]
    pub fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self::with(name, Data::None)
    }

    /// A particle with options.
    #[must_use]
    pub fn with(name: impl Into<Cow<'static, str>>, data: Data) -> Self {
        Self {
            name: name.into(),
            data,
            force: false,
        }
    }

    /// Coloured dust, the particle for precise coloured shapes.
    #[must_use]
    pub fn dust(color: Color, scale: f32) -> Self {
        Self::with("dust", Data::Dust { color, scale })
    }

    /// Dust that fades from `from` to `to`.
    #[must_use]
    pub fn transition(from: Color, to: Color, scale: f32) -> Self {
        Self::with(
            "dust_color_transition",
            Data::Transition { from, to, scale },
        )
    }

    /// Visible from far away.
    #[must_use]
    pub fn forced(mut self) -> Self {
        self.force = true;
        self
    }

    /// The same particle in another colour; one that takes no colour is unchanged.
    #[must_use]
    pub fn colored(mut self, c: Color) -> Self {
        match &mut self.data {
            Data::Dust { color, .. }
            | Data::Tint { color, .. }
            | Data::Spell { color, .. }
            | Data::Trail { color, .. } => *color = c,
            Data::Transition { from, .. } => *from = c,
            Data::None | Data::Block(_) | Data::Amount(_) | Data::Delay(_) => {}
        }
        self
    }
}
