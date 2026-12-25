//! A structure turned about the Y axis, as vanilla's `StructureTemplate` places it.

use crate::model::{Structure, StructureBlock, TestRotation};
use crate::vanilla::worldgen::features::StateRegistry;
use crate::vanilla::worldgen::structure::Rotation;

/// The block with its state turned. A block that the version lacks stays as it is.
fn state(block: &StructureBlock, by: Rotation, states: &StateRegistry) -> Option<StructureBlock> {
    let pairs: Vec<String> = block
        .properties
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    let text = format!("{}[{}]", block.name, pairs.join(","));
    let turned = states.text(states.rotate(states.parse(&text)?, by));
    let properties = turned
        .split_once('[')
        .map_or("", |(_, p)| p.trim_end_matches(']'))
        .split(',')
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    Some(StructureBlock {
        properties,
        ..block.clone()
    })
}

/// `structure` turned `by`, starting at the same corner.
pub(super) fn turned(
    structure: &Structure,
    by: TestRotation,
    states: Option<&StateRegistry>,
) -> Structure {
    let [width, _, depth] = structure.size;
    let rotation = match by {
        TestRotation::None => Rotation::None,
        TestRotation::Clockwise90 => Rotation::Clockwise90,
        TestRotation::Half => Rotation::Clockwise180,
        TestRotation::Counterclockwise90 => Rotation::Counterclockwise90,
    };
    let blocks = structure.blocks.iter().map(|block| {
        let [x, y, z] = block.pos;
        let pos = match by {
            TestRotation::None => [x, y, z],
            TestRotation::Clockwise90 => [depth - 1 - z, y, x],
            TestRotation::Half => [width - 1 - x, y, depth - 1 - z],
            TestRotation::Counterclockwise90 => [z, y, width - 1 - x],
        };
        let block = states
            .and_then(|s| state(block, rotation, s))
            .unwrap_or_else(|| block.clone());
        StructureBlock { pos, ..block }
    });
    Structure {
        size: by.size(structure.size),
        blocks: blocks.collect(),
    }
}
