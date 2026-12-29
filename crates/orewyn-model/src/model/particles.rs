//! A batch of particles with options, and its wire form
//! ([ADR-0205](../../../docs/adr/ADR-0205-particle-batches.md)).

mod target;
mod wire;

use crate::model::item::ItemStack;

pub use target::VibrationTarget;

/// The most particles in one batch.
pub const MAX_DOTS: usize = 2048;

/// The most different particles in one batch.
pub const MAX_STYLES: usize = 64;

/// The options of a particle. Which name takes which is the edge's business.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ParticleData {
    /// No options.
    None,
    /// A dust.
    Dust {
        /// `0xRRGGBB`.
        color: u32,
        /// From 0.01 to 4.
        scale: f32,
    },
    /// A dust that changes colour.
    Transition {
        /// The first colour.
        from: u32,
        /// The last colour.
        to: u32,
        /// From 0.01 to 4.
        scale: f32,
    },
    /// A colour (`0xAARRGGBB`).
    Tint(u32),
    /// A coloured spell.
    Spell {
        /// `0xAARRGGBB`.
        color: u32,
        /// The strength.
        power: f32,
    },
    /// A block state ID.
    Block(u32),
    /// A strength, a roll or a size.
    Amount(f32),
    /// Ticks to wait.
    Delay(u32),
    /// An item's own look.
    Item(Box<ItemStack>),
    /// Flies to a listener of vibrations.
    Vibration {
        /// Where to.
        to: VibrationTarget,
        /// How long it flies.
        ticks: u32,
    },
    /// Flies to a place.
    Trail {
        /// Where to.
        target: [f64; 3],
        /// `0xRRGGBB`.
        color: u32,
        /// How long it lives.
        ticks: u32,
    },
}

/// One kind of particle of a batch.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParticleStyle {
    /// A vanilla particle, without `minecraft:`.
    pub name: String,
    /// Its options.
    pub data: ParticleData,
    /// Shown from far away.
    pub force: bool,
}

/// One particle.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParticleDot {
    /// Which entry of the batch's styles.
    pub style: u8,
    /// Where.
    pub position: [f64; 3],
    /// Its velocity; zero keeps the particle's own motion.
    pub motion: [f32; 3],
}

/// Many particles of a few kinds.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParticleBatch {
    /// The kinds.
    pub styles: Vec<ParticleStyle>,
    /// The particles.
    pub dots: Vec<ParticleDot>,
}

impl ParticleStyle {
    /// A particle with no options that is not forced.
    #[must_use]
    pub fn plain(name: &str) -> Self {
        Self {
            name: name.strip_prefix("minecraft:").unwrap_or(name).to_owned(),
            data: ParticleData::None,
            force: false,
        }
    }
}

#[cfg(test)]
mod tests;
