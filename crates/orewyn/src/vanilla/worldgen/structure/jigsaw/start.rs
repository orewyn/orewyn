//! The start piece (`addPieces`), and the loop that grows the structure around it.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::alias::Aliases;
use super::child::{Assembly, State};
use super::space::Free;
use super::{Ground, Piece};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

use crate::vanilla::worldgen::structure::geom::{BBox, Pos, Rotation, add, sub};
use crate::vanilla::worldgen::structure::pool::ElementKind;
use crate::vanilla::worldgen::structure::{Element, Library};

/// The start piece, before it has a height.
pub(super) struct First {
    pub(super) element: Rc<Element>,
    /// Where its template starts.
    pub(super) origin: Pos,
    pub(super) rotation: Rotation,
    pub(super) bbox: BBox,
    /// The start jigsaw, from the origin.
    pub(super) local: Pos,
}

/// Draws the turn and the element of the start piece, so that its jigsaw named `wanted`, or
/// else its origin, is at `position`.
pub(super) fn first(
    library: &Library,
    pool: &str,
    wanted: Option<&str>,
    position: Pos,
    random: &mut LegacyRandom,
) -> Result<Option<First>, DataError> {
    let rotation = Rotation::ALL[java::index(random.next_int_bounded(4))];
    let pool = library
        .pool(pool)?
        .ok_or_else(|| DataError::invalid(format!("no pool {pool}")))?;
    if pool.elements.is_empty() {
        return Ok(None);
    }
    let pick = java::index(random.next_int_bounded(java::count(pool.elements.len())));
    let element = Rc::clone(&pool.elements[pick]);
    if matches!(element.kind, ElementKind::Empty) {
        return Ok(None);
    }
    let mut anchored = position;
    if let Some(wanted) = wanted {
        let jigsaws = library.jigsaws(&element, position, rotation, random)?;
        match jigsaws.iter().find(|j| j.name.as_deref() == Some(wanted)) {
            Some(j) => anchored = j.pos,
            None => return Ok(None),
        }
    }
    let local = sub(anchored, position);
    let origin = sub(position, local);
    let bbox = library.bounding_box(&element, origin, rotation)?;
    Ok(Some(First {
        element,
        origin,
        rotation,
        bbox,
        local,
    }))
}

impl First {
    /// The piece with its floor at the height `bottom`.
    pub(super) fn at_height(self, bottom: i32) -> Piece {
        let delta = bottom - (self.bbox.min[1] + 1);
        Piece {
            element: self.element,
            position: add(self.origin, [0, delta, 0]),
            rotation: self.rotation,
            bbox: self.bbox.moved([0, delta, 0]),
            ground_level_delta: 1,
            junctions: Vec::new(),
        }
    }
}

/// How far a structure may grow.
pub(super) struct Bounds {
    /// The most pieces deep.
    pub(super) depth: i32,
    /// The greatest distance from the centre, across and up.
    pub(super) reach: (i32, i32),
    /// The blocks kept free above the bottom and below the top of the level.
    pub(super) padding: (i32, i32),
    pub(super) expansion_hack: bool,
}

/// Grows the structure around its start piece, inside its allowed distance from `center`.
pub(super) fn grow(
    ground: &dyn Ground,
    bounds: &Bounds,
    (piece, center): (Piece, Pos),
    aliases: Aliases,
    random: LegacyRandom,
) -> Result<Vec<Piece>, DataError> {
    if bounds.depth <= 0 {
        return Ok(vec![piece]);
    }
    let (x, z) = (center[0], center[2]);
    let (across, up) = bounds.reach;
    let (lowest, highest) = ground.level();
    let space = BBox {
        min: [
            x - across,
            (center[1] - up).max(lowest + bounds.padding.0),
            z - across,
        ],
        max: [
            x + across,
            (center[1] + up).min(highest - bounds.padding.1),
            z + across,
        ],
    };
    let mut assembly = Assembly {
        ground,
        aliases,
        random,
        max_depth: bounds.depth,
        expansion_hack: bounds.expansion_hack,
        free: vec![Free::new(space, vec![piece.bbox])],
        pieces: vec![piece],
        queue: BTreeMap::new(),
    };
    assembly.grow()?;
    Ok(assembly.pieces)
}

impl Assembly<'_> {
    fn grow(&mut self) -> Result<(), DataError> {
        self.place_children(State {
            piece: 0,
            free: 0,
            depth: 0,
        })?;
        // `SequencedPriorityIterator`: highest priority first, first in first out within it.
        while let Some(state) = self.queue.last_entry().and_then(|mut e| {
            let next = e.get_mut().pop_front();
            if e.get().is_empty() {
                e.remove();
            }
            next
        }) {
            self.place_children(state)?;
        }
        Ok(())
    }

    pub(super) fn enqueue(&mut self, priority: i32, state: State) {
        self.queue.entry(priority).or_default().push_back(state);
    }
}
