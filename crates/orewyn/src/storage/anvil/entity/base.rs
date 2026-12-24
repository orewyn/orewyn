//! The fields of every entity (`Entity.saveWithoutId`).

use crate::protocol::{Nbt, NbtCompound};

nbt_fields! {
    /// The fields of every entity.
    Base {
        /// The position.
        pos: [f64; 3] = "Pos",
        /// The velocity in blocks per tick.
        motion: [f64; 3] = "Motion",
        /// Yaw and pitch in degrees.
        rotation: [f32; 2] = "Rotation",
        /// The distance fallen.
        fall_distance: f64 = "fall_distance",
        /// Ticks until the fire goes out.
        fire: i16 = "Fire",
        /// Air left, in ticks.
        air: i16 = "Air",
        /// Whether it stands on a block.
        on_ground: bool = "OnGround",
        /// Whether damage is ignored.
        invulnerable: bool = "Invulnerable",
        /// Ticks of invulnerability left.
        invulnerable_time: i32 = "invulnerable_time",
        /// Ticks until a portal works again.
        portal_cooldown: i32 = "PortalCooldown",
        /// The UUID.
        uuid: [i32; 4] = "UUID",
        /// The custom name, a text component.
        custom_name: Nbt = "CustomName",
        /// Whether the name shows at all times.
        custom_name_visible: bool = "CustomNameVisible",
        /// Whether it makes no sound.
        silent: bool = "Silent",
        /// Whether gravity is off.
        no_gravity: bool = "NoGravity",
        /// Whether it glows.
        glowing: bool = "Glowing",
        /// Ticks frozen.
        ticks_frozen: i32 = "TicksFrozen",
        /// Whether it looks on fire without burning.
        has_visual_fire: bool = "HasVisualFire",
        /// Scoreboard tags.
        tags: Vec<String> = "Tags",
        /// Custom data.
        data: NbtCompound = "data",
    }
}
