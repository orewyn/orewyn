//! Interaction entities.

use crate::protocol::NbtCompound;

nbt_fields! {
    /// An interaction entity: a box that players click.
    Interaction {
        /// The width of the box.
        width: f32 = "width",
        /// The height of the box.
        height: f32 = "height",
        /// Whether a click swings the arm.
        response: bool = "response",
        /// The last attack, `{player, timestamp}`.
        attack: NbtCompound = "attack",
        /// The last use, `{player, timestamp}`.
        interaction: NbtCompound = "interaction",
    }
}
