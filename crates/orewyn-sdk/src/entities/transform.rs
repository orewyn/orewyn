//! What every display entity has: where and how it shows its content.

use orewyn_shared::world::tag::Tag;

use super::choices::Billboard;
use super::data::{EntityData, floats, int};

impl EntityData {
    /// Moves what a display shows, in blocks, from the entity's place.
    #[must_use]
    pub fn translation(self, blocks: [f32; 3]) -> Self {
        self.set("translation", floats(&blocks))
    }

    /// Stretches what a display shows.
    #[must_use]
    pub fn scale(self, scale: [f32; 3]) -> Self {
        self.set("scale", floats(&scale))
    }

    /// The rotation of a display before its scale, as a quaternion `[x, y, z, w]`.
    #[must_use]
    pub fn right_rotation(self, quaternion: [f32; 4]) -> Self {
        self.set("right_rotation", floats(&quaternion))
    }

    /// The rotation of a display after its scale, as a quaternion `[x, y, z, w]`.
    #[must_use]
    pub fn left_rotation(self, quaternion: [f32; 4]) -> Self {
        self.set("left_rotation", floats(&quaternion))
    }

    /// Which way a display turns to face the viewer.
    #[must_use]
    pub fn billboard(self, billboard: Billboard) -> Self {
        self.set("billboard", Tag::Byte(billboard as i8))
    }

    /// Lights a display with these block and sky light levels, 0 to 15, whatever
    /// is around it.
    #[must_use]
    pub fn brightness(self, block: u8, sky: u8) -> Self {
        let packed = i32::from(block.min(15)) << 4 | i32::from(sky.min(15)) << 20;
        self.set("brightness", Tag::Int(packed))
    }

    /// Lights a display by the light at its place again.
    #[must_use]
    pub fn natural_brightness(self) -> Self {
        self.set("brightness", Tag::Int(-1))
    }

    /// How far a display is seen: a factor on the client's distance, 1 at first.
    #[must_use]
    pub fn view_range(self, factor: f32) -> Self {
        self.set("view_range", Tag::Float(factor))
    }

    /// The round shadow below a display: none at first.
    #[must_use]
    pub fn shadow(self, radius: f32, strength: f32) -> Self {
        self.set("shadow_radius", Tag::Float(radius))
            .set("shadow_strength", Tag::Float(strength))
    }

    /// The colour of the outline of a glowing display, as `0xRRGGBB`.
    #[must_use]
    pub fn glow_color(self, rgb: u32) -> Self {
        self.set("glow_color_override", int(rgb & 0x00FF_FFFF))
    }

    /// Makes the client move to a new transformation over some ticks, `delay`
    /// ticks from now, instead of jumping.
    #[must_use]
    pub fn interpolate(self, delay: i32, ticks: u32) -> Self {
        self.set("start_interpolation", Tag::Int(delay))
            .set("interpolation_duration", int(ticks))
    }

    /// Over how many ticks, at most 59, the client moves a teleported display.
    #[must_use]
    pub fn teleport_duration(self, ticks: u32) -> Self {
        self.set("teleport_duration", int(ticks.min(59)))
    }
}
