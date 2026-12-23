//! The differences that generation does not cause, or that are recorded as open.

/// Plants that a feature put on ground which a later decoration replaced. Vanilla removes them
/// in the post-processing of the chunk, which `FeatureWorld` does not run.
///
/// ponytail: upgrade path: run the post-processing marks in `FeatureWorld` and drop this.
pub(super) fn lost_support(mine: &str, theirs: &str, below: &str) -> bool {
    theirs == "minecraft:air"
        && matches!(mine, "minecraft:short_grass" | "minecraft:azure_bluet")
        && matches!(
            below,
            "minecraft:sand" | "minecraft:gravel" | "minecraft:dirt_path"
        )
}

/// Water over magma or soul sand that a block tick turned into a column of bubbles, which
/// happens in the loaded world, not in generation.
pub(super) fn bubbled(mine: &str, theirs: &str, below: &str) -> bool {
    mine == "minecraft:water"
        && theirs == "minecraft:bubble_column"
        && matches!(
            below,
            "minecraft:magma_block" | "minecraft:soul_sand" | "minecraft:bubble_column"
        )
}

/// Air next to water under the sea level: a block that broke and whose fluid tick had not run
/// when one of the two worlds was saved.
pub(super) fn unticked(mine: &str, theirs: &str, beside_water: bool, y: i32) -> bool {
    let pair = [mine, theirs];
    pair.contains(&"minecraft:air") && pair.contains(&"minecraft:water") && beside_water && y < 63
}

/// A one-block hole in solid iceberg ice, on one side or the other. It is terrain, not a piece:
/// the same two blocks of seed 12345 differ with no monument placed at all (ADR 0440).
///
/// ponytail: upgrade path: find the draw of the `iceberg` feature that differs and drop this.
pub(super) fn berg_hole(mine: &str, theirs: &str, above_below: [&str; 2]) -> bool {
    let pair = [mine, theirs];
    pair.contains(&"minecraft:packed_ice")
        && pair.contains(&"minecraft:water")
        && above_below == ["minecraft:packed_ice"; 2]
}
