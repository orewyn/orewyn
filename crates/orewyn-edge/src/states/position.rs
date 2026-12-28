//! Block positions between the wire and the arrays of the model.

use crate::edge::error::EdgeError;
use crate::edge::states::world::setup;
use crate::protocol::Position;

pub(super) const fn coords(p: Position) -> [i32; 3] {
    [p.x(), p.y(), p.z()]
}

/// Fails for a block outside what the wire can name.
pub(super) fn position([x, y, z]: [i32; 3]) -> Result<Position, EdgeError> {
    Position::new(x, y, z).map_err(|e| setup(&e))
}
