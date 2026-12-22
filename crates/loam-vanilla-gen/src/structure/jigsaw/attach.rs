//! Joining a fitted child to its parent: the junctions, the taken space and the queue.

use super::child::{Assembly, Source, State};
use super::{Junction, Piece};
use crate::data::DataError;
use crate::structure::template::Jigsaw;

impl Assembly<'_, '_> {
    pub(super) fn attach(
        &mut self,
        source: &mut Source,
        jigsaw: &Jigsaw,
        mut piece: Piece,
        delta: i32,
    ) -> Result<(), DataError> {
        let junction_y = if source.rigid {
            source.box_y + source.local_y
        } else if piece.element.rigid {
            piece.bbox.min[1] + jigsaw.pos[1]
        } else {
            self.base_height(source)? + delta / 2
        };
        piece.junctions.push(Junction {
            x: source.jigsaw.pos[0],
            ground_y: junction_y - jigsaw.pos[1] + piece.ground_level_delta,
            z: source.jigsaw.pos[2],
            delta_y: -delta,
            other_rigid: source.rigid,
        });
        let junction = Junction {
            x: source.target[0],
            ground_y: junction_y - source.local_y + source.ground_delta,
            z: source.target[2],
            delta_y: delta,
            other_rigid: piece.element.rigid,
        };
        if let Some(free) = self.free.get_mut(source.free) {
            free.taken.push(piece.bbox);
        }
        if let Some(parent) = self.pieces.get_mut(source.state.piece) {
            parent.junctions.push(junction);
        }
        self.pieces.push(piece);
        let depth = source.state.depth + 1;
        if depth <= self.max_depth {
            let state = State {
                piece: self.pieces.len() - 1,
                free: source.free,
                depth,
            };
            self.enqueue(source.jigsaw.placement_priority, state);
        }
        Ok(())
    }
}
