//! Experience orbs (`ExperienceOrb`).

nbt_fields! {
    /// An experience orb.
    ExperienceOrb {
        /// The health.
        health: i16 = "Health",
        /// Ticks lived.
        age: i16 = "Age",
        /// The experience in one orb.
        value: i16 = "Value",
        /// How many orbs are merged into this one.
        count: i32 = "Count",
    }
}
