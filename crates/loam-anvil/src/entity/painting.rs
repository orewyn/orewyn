//! Paintings.

nbt_fields! {
    /// A painting.
    Painting {
        /// The block the painting hangs from.
        block_pos: [i32; 3] = "block_pos",
        /// The side it faces, in the 2D numbering: 0 south, 1 west, 2 north, 3 east.
        facing: i8 = "facing",
        /// The painting variant.
        variant: String = "variant",
    }
}
