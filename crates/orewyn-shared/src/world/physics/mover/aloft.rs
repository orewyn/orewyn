//! How a body that is not held to the ground moves through the air, beyond a mob that flies as
//! a bee does.

/// The way through the air of a living entity that is no player, as that of version 26.4.1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Aloft {
    /// Gravity pulls it, or it flies as a bee does.
    #[default]
    Plain,
    /// No gravity pulls it, and air, water and lava slow it on every axis, as `travelFlying`
    /// of the ghasts and phantoms. The number is what a full input adds to the speed in one
    /// tick.
    Soars(f32),
    /// No gravity pulls it, and no block or fluid stops it, as the vex and the ender dragon.
    Ghosts {
        /// What a full input adds to the speed in one tick.
        speed: f32,
        /// What the air leaves of the level speed.
        drag: f64,
        /// What the air leaves of the speed up and down.
        drag_y: f64,
    },
    /// It loses two fifths of its speed up and down in each tick, as the Wither.
    Damps,
}
