//! Leash knots. Vanilla 26.4.1 adds no data of its own when it saves one
//! (`LeashFenceKnotEntity.addAdditionalSaveData` is empty); a knot read from
//! an older world may carry `block_pos`.

nbt_fields! {
    /// A leash knot on a fence.
    LeashKnot {
        /// The fence block.
        block_pos: [i32; 3] = "block_pos",
    }
}
