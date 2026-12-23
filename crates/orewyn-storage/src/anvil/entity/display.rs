//! The fields that block, item and text displays share (`Display`).

use orewyn_protocol::{Nbt, NbtCompound};

nbt_fields! {
    /// The fields of every display entity.
    Display {
        /// The transformation: a compound, or a matrix of 16 floats.
        transformation: Nbt = "transformation",
        /// Ticks to move to a new transformation.
        interpolation_duration: i32 = "interpolation_duration",
        /// Ticks before the interpolation starts.
        start_interpolation: i32 = "start_interpolation",
        /// Ticks to move to a new position.
        teleport_duration: i32 = "teleport_duration",
        /// `fixed`, `vertical`, `horizontal` or `center`.
        billboard: String = "billboard",
        /// The view range factor.
        view_range: f32 = "view_range",
        /// The radius of the shadow.
        shadow_radius: f32 = "shadow_radius",
        /// The strength of the shadow.
        shadow_strength: f32 = "shadow_strength",
        /// The width of the culling box; 0 turns culling off.
        width: f32 = "width",
        /// The height of the culling box.
        height: f32 = "height",
        /// The glow colour, or -1 for the team colour.
        glow_color_override: i32 = "glow_color_override",
        /// `{block, sky}` light levels that replace the world's.
        brightness: NbtCompound = "brightness",
    }
}
