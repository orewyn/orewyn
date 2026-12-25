//! End crystals.

nbt_fields! {
    /// An end crystal.
    EndCrystal {
        /// Whether it stands on a plate of bedrock.
        show_bottom: bool = "ShowBottom",
        /// The block that its beam points at.
        beam_target: [i32; 3] = "beam_target",
    }
}
