//! Cushions.

nbt_fields! {
    /// A cushion.
    Cushion {
        /// The block it is in.
        block_pos: [i32; 3] = "block_pos",
        /// Its dye colour, such as `red`.
        color: String = "color",
    }
}
