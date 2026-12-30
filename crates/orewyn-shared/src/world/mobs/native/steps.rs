//! The steps that a mind takes over several ticks.

use crate::world::Vec3;

/// A step of a mob that eats grass, as vanilla does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Graze {
    /// It lowers its head.
    Starts,
    /// It takes the bite.
    Bites,
}

/// A step of a squid's stroke, as vanilla does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Jet {
    /// Its tentacles start a new stroke, which its clients must hear of.
    Starts,
    /// It pushes off with this velocity.
    Push(Vec3),
    /// It glides and slows down.
    Glide,
}

/// A change of a mob that rolls up, as the states of `Armadillo` of 26.4.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curl {
    /// It starts to roll up.
    Rolls,
    /// It is rolled up.
    Hides,
    /// It puts its head out for a moment.
    Peeks,
    /// It starts to unroll.
    Unrolls,
    /// It stands again.
    Stands,
}
