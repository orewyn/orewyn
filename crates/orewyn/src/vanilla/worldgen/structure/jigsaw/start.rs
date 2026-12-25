//! The start piece (`addPieces`), and the loop that grows the structure around it.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeMap;
use std::rc::Rc;

use serde_json::Value;

use super::alias::Aliases;
use super::child::{Assembly, State};
use super::space::Free;
use super::{Ground, Piece};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::structure::context::{Context, Detail};
use crate::vanilla::worldgen::structure::geom::{BBox, Pos, Rotation, add, sub};
use crate::vanilla::worldgen::structure::heights::Surface;
use crate::vanilla::worldgen::structure::json::{full_id, int};
use crate::vanilla::worldgen::structure::pool::ElementKind;
use crate::vanilla::worldgen::structure::pool::{Element, Library};

/// A number, or `{key: n}`, as `max_distance_from_center` and `dimension_padding` allow.
fn pair(v: &Value, first: &str, second: &str, default: i32) -> (i32, i32) {
    let n = |v: &Value| v.as_i64().map_or(default, java::l2i);
    if v.is_object() {
        (n(&v[first]), n(&v[second]))
    } else {
        (n(v), n(v))
    }
}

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

/// The pieces of a jigsaw start at chunk `(cx, cz)`, or `None` when the start piece does not
/// fit or its biome does not allow the structure.
pub(crate) fn start(
    ctx: &Context<'_>,
    def: &Value,
    mut random: LegacyRandom,
    (cx, cz): (i32, i32),
) -> Result<Option<Vec<Piece>>, DataError> {
    let start_height = ctx.sample_height(&def["start_height"], &mut random)?;
    let position = [cx * 16, start_height, cz * 16];
    let aliases = Aliases::new(&def["pool_aliases"], position, ctx.terrain.seed());
    let start_pool = full_id(def["start_pool"].as_str().unwrap_or_default());
    let wanted = def["start_jigsaw_name"].as_str().map(full_id);
    let pool = aliases.lookup(&start_pool);
    let Some(first) = first(ctx.library, pool, wanted.as_deref(), position, &mut random)? else {
        return Ok(None);
    };
    let [x, z] = [0, 2].map(|a| i32::midpoint(first.bbox.max[a], first.bbox.min[a]));
    let local_y = first.local[1];
    let bottom = match def["project_start_to_heightmap"].as_str() {
        None => first.origin[1],
        Some(map) => {
            let surface = if map == "OCEAN_FLOOR_WG" {
                Surface::OceanFloor
            } else {
                Surface::World
            };
            // The centre is `local_y` above the bottom: no biome there, no height needed.
            if !ctx.may_allow_over_surface(x, z, position[1] + local_y) {
                return Ok(None);
            }
            position[1] + ctx.heights.first_free(ctx.terrain, x, z, surface)
        }
    };
    let piece = first.at_height(bottom);
    let padding = pair(&def["dimension_padding"], "bottom", "top", 0);
    let (lowest, highest) = ctx.level();
    let bbox = piece.bbox;
    if padding != (0, 0) && (bbox.min[1] < lowest + padding.0 || bbox.max[1] > highest - padding.1)
    {
        return Ok(None);
    }
    let center = [x, bottom + local_y, z];
    if !ctx.biome_allows(center) {
        return Ok(None);
    }
    if ctx.detail == Detail::Point {
        return Ok(Some(vec![piece]));
    }
    let depth = int(def, "size", "jigsaw structure")?;
    let bounds = Bounds {
        depth,
        reach: pair(
            &def["max_distance_from_center"],
            "horizontal",
            "vertical",
            80,
        ),
        padding,
        expansion_hack: def["use_expansion_hack"].as_bool().unwrap_or(false),
    };
    grow(ctx, &bounds, (piece, center), aliases, random).map(Some)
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
