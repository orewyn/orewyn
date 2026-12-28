//! Particles with options: what one looks like, and a [`Frame`] of them that
//! [`Ctx::show`](crate::Ctx) sends to a player.
//!
//! ```
//! use orewyn::particles::{Frame, Particle};
//! use orewyn::prelude::*;
//! use orewyn::text::Rgb;
//!
//! fn spark(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let mut frame = Frame::new();
//!     let dust = Particle::dust(Rgb(0x33, 0xcc, 0xff), 1.0);
//!     frame.push(&dust, Vec3::new(0.5, 65.0, 0.5), Vec3::default());
//!     ctx.show(player, &frame)
//! }
//! # let _ = spark;
//! ```

mod frame;

pub use frame::{Dot, Frame, MAX_DOTS, MAX_STYLES};

use alloc::borrow::Cow;
use alloc::boxed::Box;

use crate::items::Item;
use crate::text::Rgb;
use crate::vec3::Vec3;
use crate::{BlockPos, Uuid};

/// Where a `vibration` particle flies.
// closed: vanilla has these two position sources.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Destination {
    /// The middle of a block.
    Block(BlockPos),
    /// An entity or a player. Where nobody has the UUID, the particle is not shown.
    Entity {
        /// Its UUID.
        uuid: Uuid,
        /// How far above its feet it flies.
        y_offset: f32,
    },
}

/// The options of a particle.
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub enum Data {
    /// No options: `flame`, `end_rod`, `heart` and most others.
    #[default]
    None,
    /// `dust`: a colour and a size from 0.01 to 4.
    Dust {
        /// The colour.
        color: Rgb,
        /// The size.
        scale: f32,
    },
    /// `dust_color_transition`: a dust that fades from one colour to another.
    Transition {
        /// The first colour.
        from: Rgb,
        /// The last colour.
        to: Rgb,
        /// The size.
        scale: f32,
    },
    /// `entity_effect`, `flash`, `tinted_leaves`: a colour and an opacity.
    Tint {
        /// The colour.
        color: Rgb,
        /// The opacity.
        alpha: u8,
    },
    /// `effect`, `instant_effect`: a colour and a strength.
    Spell {
        /// The colour.
        color: Rgb,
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
    /// `item`: the look of an item.
    Item(Box<Item>),
    /// `vibration`: flies to `destination` for `ticks`.
    Vibration {
        /// Where it goes.
        destination: Destination,
        /// How long it flies.
        ticks: u32,
    },
    /// `trail`: flies to `target` and lives for `ticks` (at least 1).
    Trail {
        /// Where it goes, in the same space as the dots.
        target: Vec3,
        /// The colour.
        color: Rgb,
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
    /// The options. They must be the ones the name takes.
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
    pub fn dust(color: Rgb, scale: f32) -> Self {
        Self::with("dust", Data::Dust { color, scale })
    }

    /// Visible from far away.
    #[must_use]
    pub fn forced(mut self) -> Self {
        self.force = true;
        self
    }
}
