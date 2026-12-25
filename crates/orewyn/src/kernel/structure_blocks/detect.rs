//! The detect button: the size of a save block's box from the corner blocks of its name.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::tick::State;
use crate::model::{StructureMode, StructureSettings, structure_id};

/// How far around the block vanilla looks for corners, along x and z.
const REACH: i32 = 80;

/// The box around the corners, with one corner also around the block itself: its offset
/// from `pos` and its size, inside the corners. `None` where that leaves no blocks.
fn inside(pos: Pos, corners: &[Pos]) -> Option<([i32; 3], [i32; 3])> {
    let points = corners.iter().chain((corners.len() == 1).then_some(&pos));
    let first = *corners.first()?;
    let (low, high) = points.fold((first, first), |(low, high), p| {
        let each = |a: Pos, f: fn(i32, i32) -> i32| [0, 1, 2].map(|i| f(a[i], p[i]));
        (each(low, i32::min), each(high, i32::max))
    });
    let span = [0, 1, 2].map(|i| high[i] - low[i]);
    let max = crate::model::MAX_STRUCTURE_SIDE;
    span.iter().all(|s| *s > 1).then(|| {
        (
            [0, 1, 2].map(|i| (low[i] - pos[i] + 1).clamp(-max, max)),
            span.map(|s| (s - 1).min(max)),
        )
    })
}

impl State {
    /// Detects the size for the block at `pos`; the message key of how it went.
    pub(super) fn detect_size(
        &mut self,
        world: &str,
        pos: Pos,
        settings: &StructureSettings,
    ) -> &'static str {
        let found = self
            .container_format(world)
            .filter(|_| settings.mode == StructureMode::Save)
            .and_then(|format| {
                let low = [pos[0] - REACH, pos[1], pos[2] - REACH];
                let high = [pos[0] + REACH, pos[1], pos[2] + REACH];
                let chunks = self.chunks.get(world)?;
                let corners: Vec<Pos> = chunks
                    .block_entities_between(low, high)
                    .filter(|(at, _)| self.name_of_block(world, *at) == Some(super::BLOCK))
                    .filter(|(_, nbt)| {
                        let other = format.read_structure_block(nbt);
                        other.mode == StructureMode::Corner
                            && structure_id(&other.name).as_deref() == Some(&settings.name)
                    })
                    .map(|(at, _)| at)
                    .collect();
                inside(pos, &corners)
            });
        let Some((offset, size)) = found else {
            return "structure_block.size_failure";
        };
        let sized = StructureSettings {
            offset,
            size,
            ..settings.clone()
        };
        self.write_structure_block(world, pos, &sized);
        "structure_block.size_success"
    }
}

#[cfg(test)]
mod tests {
    use super::inside;

    #[test]
    fn the_box_lies_inside_two_corners_or_one_and_the_block() {
        let two = inside([0, 0, 0], &[[1, 0, 1], [5, 4, 6]]);
        assert_eq!(two, Some(([2, 1, 2], [3, 3, 4])));
        let one = inside([0, 0, 0], &[[4, 3, 4]]);
        assert_eq!(one, Some(([1, 1, 1], [3, 2, 3])));
        assert_eq!(inside([0, 0, 0], &[]), None);
        assert_eq!(inside([0, 0, 0], &[[1, 1, 1]]), None);
    }
}
