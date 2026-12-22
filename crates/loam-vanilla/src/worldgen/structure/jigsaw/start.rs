//! The start piece (`addPieces`), and the loop that grows the structure around it.

use std::collections::BTreeMap;
use std::rc::Rc;

use serde_json::Value;

use super::Piece;
use super::alias::Aliases;
use super::child::{Assembly, State};
use super::space::Free;
use crate::worldgen::data::DataError;
use crate::worldgen::random::{LegacyRandom, RandomSource};
use crate::worldgen::structure::context::{Context, Detail};
use crate::worldgen::structure::geom::{BBox, Pos, Rotation, add, sub};
use crate::worldgen::structure::heights::Surface;
use crate::worldgen::structure::json::{full_id, int};
use crate::worldgen::structure::pool::ElementKind;

/// The lowest block and the last one of the overworld.
const HEIGHT: (i32, i32) = (-64, 319);

/// `HeightProvider.sample` with the anchors of the overworld.
fn height(v: &Value, random: &mut LegacyRandom) -> Result<i32, DataError> {
    let anchor = |a: &Value| -> Result<i32, DataError> {
        let n = |key: &str| a[key].as_i64().map(|n| n as i32);
        n("absolute")
            .or_else(|| n("above_bottom").map(|n| HEIGHT.0 + n))
            .or_else(|| n("below_top").map(|n| HEIGHT.1 - n))
            .ok_or_else(|| DataError::invalid("vertical anchor"))
    };
    if v["type"].as_str() == Some("minecraft:uniform") {
        let (min, max) = (anchor(&v["min_inclusive"])?, anchor(&v["max_inclusive"])?);
        return Ok(random.next_int_between_inclusive(min, max));
    }
    anchor(v)
}

/// A number, or `{key: n}`, as `max_distance_from_center` and `dimension_padding` allow.
fn pair(v: &Value, first: &str, second: &str, default: i32) -> (i32, i32) {
    let n = |v: &Value| v.as_i64().map_or(default, |n| n as i32);
    if v.is_object() {
        (n(&v[first]), n(&v[second]))
    } else {
        (n(v), n(v))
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
    let start_height = height(&def["start_height"], &mut random)?;
    let position = [cx * 16, start_height, cz * 16];
    let aliases = Aliases::new(&def["pool_aliases"], position, ctx.terrain.seed());
    let rotation = Rotation::ALL[random.next_int_bounded(4) as usize];
    let start_pool = full_id(def["start_pool"].as_str().unwrap_or_default());
    let pool = ctx
        .library
        .pool(aliases.lookup(&start_pool))?
        .ok_or_else(|| DataError::invalid(format!("no pool {start_pool}")))?;
    if pool.elements.is_empty() {
        return Ok(None);
    }
    let pick = random.next_int_bounded(pool.elements.len() as i32) as usize;
    let element = Rc::clone(&pool.elements[pick]);
    if matches!(element.kind, ElementKind::Empty) {
        return Ok(None);
    }
    let mut anchored = position;
    if let Some(wanted) = def["start_jigsaw_name"].as_str() {
        let wanted = full_id(wanted);
        let jigsaws = ctx
            .library
            .jigsaws(&element, position, rotation, &mut random)?;
        match jigsaws.iter().find(|j| j.name.as_deref() == Some(&*wanted)) {
            Some(j) => anchored = j.pos,
            None => return Ok(None),
        }
    }
    let local = sub(anchored, position);
    let adjusted = sub(position, local);
    let mut bbox = ctx.library.bounding_box(&element, adjusted, rotation)?;
    let [x, z] = [0, 2].map(|a| i32::midpoint(bbox.max[a], bbox.min[a]));
    let bottom = match def["project_start_to_heightmap"].as_str() {
        None => adjusted[1],
        Some(map) => {
            let surface = if map == "OCEAN_FLOOR_WG" {
                Surface::OceanFloor
            } else {
                Surface::World
            };
            // The centre is `local[1]` above the bottom: no biome there, no height needed.
            if !ctx.may_allow_over_surface(x, z, position[1] + local[1]) {
                return Ok(None);
            }
            position[1] + ctx.heights.first_free(ctx.terrain, x, z, surface)
        }
    };
    let delta = bottom - (bbox.min[1] + 1);
    bbox = bbox.moved([0, delta, 0]);
    let piece = Piece {
        element,
        position: add(adjusted, [0, delta, 0]),
        rotation,
        bbox,
        ground_level_delta: 1,
        junctions: Vec::new(),
    };
    let padding = pair(&def["dimension_padding"], "bottom", "top", 0);
    if padding != (0, 0)
        && (bbox.min[1] < HEIGHT.0 + padding.0 || bbox.max[1] > HEIGHT.1 - padding.1)
    {
        return Ok(None);
    }
    let center = [x, bottom + local[1], z];
    if !ctx.biome_allows(center) {
        return Ok(None);
    }
    if ctx.detail == Detail::Point {
        return Ok(Some(vec![piece]));
    }
    grow(ctx, def, (piece, center), aliases, random)
}

/// Grows the structure around its start piece, inside its allowed distance from `center`.
fn grow(
    ctx: &Context<'_>,
    def: &Value,
    (piece, center): (Piece, Pos),
    aliases: Aliases,
    random: LegacyRandom,
) -> Result<Option<Vec<Piece>>, DataError> {
    let depth = int(def, "size", "jigsaw structure")?;
    if depth <= 0 {
        return Ok(Some(vec![piece]));
    }
    let (x, z) = (center[0], center[2]);
    let padding = pair(&def["dimension_padding"], "bottom", "top", 0);
    let bbox = piece.bbox;
    let (across, up) = pair(
        &def["max_distance_from_center"],
        "horizontal",
        "vertical",
        80,
    );
    let space = BBox {
        min: [
            x - across,
            (center[1] - up).max(HEIGHT.0 + padding.0),
            z - across,
        ],
        max: [
            x + across,
            (center[1] + up).min(HEIGHT.1 - padding.1),
            z + across,
        ],
    };
    let mut assembly = Assembly {
        ctx,
        aliases,
        random,
        max_depth: depth,
        expansion_hack: def["use_expansion_hack"].as_bool().unwrap_or(false),
        free: vec![Free::new(space, vec![bbox])],
        pieces: vec![piece],
        queue: BTreeMap::new(),
    };
    assembly.grow()?;
    Ok(Some(assembly.pieces))
}

impl Assembly<'_, '_> {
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
