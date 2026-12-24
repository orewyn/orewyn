//! `Placer.tryPlacingChildren`: one child for each jigsaw of a piece.

use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

use super::Piece;
use super::alias::Aliases;
use super::space::Free;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::structure::context::Context;
use crate::vanilla::worldgen::structure::geom::{BBox, Rotation, add, sub};
use crate::vanilla::worldgen::structure::heights::Surface;
use crate::vanilla::worldgen::structure::pool::{Element, ElementKind};
use crate::vanilla::worldgen::structure::template::Jigsaw;

/// A piece waiting for its children.
#[derive(Clone, Copy)]
pub(super) struct State {
    pub(super) piece: usize,
    pub(super) free: usize,
    pub(super) depth: i32,
}

/// One start being grown.
pub(super) struct Assembly<'c, 'a> {
    pub(super) ctx: &'c Context<'a>,
    pub(super) aliases: Aliases,
    pub(super) random: LegacyRandom,
    pub(super) max_depth: i32,
    pub(super) expansion_hack: bool,
    pub(super) free: Vec<Free>,
    pub(super) pieces: Vec<Piece>,
    pub(super) queue: BTreeMap<i32, VecDeque<State>>,
}

/// The jigsaw being connected, and what is computed once for it.
pub(super) struct Source {
    pub(super) state: State,
    pub(super) jigsaw: Jigsaw,
    /// The position the child's jigsaw must take.
    pub(super) target: [i32; 3],
    pub(super) local_y: i32,
    pub(super) free: usize,
    pub(super) rigid: bool,
    pub(super) box_y: i32,
    pub(super) ground_delta: i32,
    base_height: Option<i32>,
}

impl Assembly<'_, '_> {
    pub(super) fn place_children(&mut self, state: State) -> Result<(), DataError> {
        let Some(piece) = self.pieces.get(state.piece) else {
            return Ok(());
        };
        let (element, position, rotation, bbox, ground_delta) = (
            Rc::clone(&piece.element),
            piece.position,
            piece.rotation,
            piece.bbox,
            piece.ground_level_delta,
        );
        let jigsaws = self
            .ctx
            .library
            .jigsaws(&element, position, rotation, &mut self.random)?;
        let mut inside = None;
        for jigsaw in jigsaws {
            let target = add(jigsaw.pos, jigsaw.front.step());
            let Some(candidates) = self.candidates(&jigsaw.pool, state.depth)? else {
                continue;
            };
            let free = if bbox.contains(target) {
                *inside.get_or_insert_with(|| {
                    self.free.push(Free::new(bbox, Vec::new()));
                    self.free.len() - 1
                })
            } else {
                state.free
            };
            let mut source = Source {
                state,
                target,
                local_y: jigsaw.pos[1] - bbox.min[1],
                jigsaw,
                free,
                rigid: element.rigid,
                box_y: bbox.min[1],
                ground_delta,
                base_height: None,
            };
            self.try_candidates(&mut source, &candidates)?;
        }
        Ok(())
    }

    /// The elements to try for a jigsaw of pool `id`, in order; `None` skips the jigsaw.
    fn candidates(&mut self, id: &str, depth: i32) -> Result<Option<Vec<Rc<Element>>>, DataError> {
        let library = &self.ctx.library;
        let id = self.aliases.lookup(id);
        let empty = "minecraft:empty";
        let Some(pool) = library.pool(id)? else {
            return Ok(None);
        };
        if pool.elements.is_empty() && id != empty {
            return Ok(None);
        }
        let Some(fallback) = library.pool(&pool.fallback)? else {
            return Ok(None);
        };
        if fallback.elements.is_empty() && pool.fallback != empty {
            return Ok(None);
        }
        let mut out = Vec::new();
        if depth != self.max_depth {
            out.clone_from(&pool.elements);
            self.random.shuffle(&mut out);
        }
        let mut rest = fallback.elements.clone();
        self.random.shuffle(&mut rest);
        out.append(&mut rest);
        Ok(Some(out))
    }

    fn try_candidates(
        &mut self,
        source: &mut Source,
        candidates: &[Rc<Element>],
    ) -> Result<(), DataError> {
        for element in candidates {
            if matches!(element.kind, ElementKind::Empty) {
                break;
            }
            let mut rotations = Rotation::ALL;
            self.random.shuffle(&mut rotations);
            for rotation in rotations {
                if self.try_rotation(source, element, rotation)? {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    /// `expandTo`: the height the box must have for the children it could hold inside.
    fn expansion(&self, jigsaws: &[Jigsaw], hack_box: &BBox) -> Result<i32, DataError> {
        if !self.expansion_hack || hack_box.y_span() > 16 {
            return Ok(0);
        }
        let mut most = 0;
        for j in jigsaws {
            if !hack_box.contains(add(j.pos, j.front.step())) {
                continue;
            }
            let library = &self.ctx.library;
            let id = self.aliases.lookup(&j.pool);
            let Some(pool) = library.pool(id)? else {
                continue;
            };
            most = most
                .max(library.max_height(id)?)
                .max(library.max_height(&pool.fallback)?);
        }
        Ok(most)
    }

    pub(super) fn base_height(&self, source: &mut Source) -> i32 {
        if let Some(h) = source.base_height {
            return h;
        }
        let [x, _, z] = source.jigsaw.pos;
        let ctx = self.ctx;
        let h = ctx.heights.first_free(ctx.terrain, x, z, Surface::World);
        source.base_height = Some(h);
        h
    }

    /// Places `element` turned by `rotation` on the source jigsaw, if a jigsaw of it connects
    /// and the box fits.
    fn try_rotation(
        &mut self,
        source: &mut Source,
        element: &Rc<Element>,
        rotation: Rotation,
    ) -> Result<bool, DataError> {
        let library = &self.ctx.library;
        let jigsaws = library.jigsaws(element, [0; 3], rotation, &mut self.random)?;
        let hack_box = library.bounding_box(element, [0; 3], rotation)?;
        let expand_to = self.expansion(&jigsaws, &hack_box)?;
        for jigsaw in &jigsaws {
            if !can_attach(&source.jigsaw, jigsaw) {
                continue;
            }
            let raw_position = sub(source.target, jigsaw.pos);
            let raw = self
                .ctx
                .library
                .bounding_box(element, raw_position, rotation)?;
            let delta = source.local_y - jigsaw.pos[1] + source.jigsaw.front.step()[1];
            let both_rigid = source.rigid && element.rigid;
            let box_y = if both_rigid {
                source.box_y + delta
            } else {
                self.base_height(source) - jigsaw.pos[1]
            };
            let offset = box_y - raw.min[1];
            let mut bbox = raw.moved([0, offset, 0]);
            if expand_to > 0 {
                let new_height = (expand_to + 1).max(bbox.max[1] - bbox.min[1]);
                bbox.max[1] = bbox.max[1].max(bbox.min[1] + new_height);
            }
            if !self.free.get(source.free).is_some_and(|f| f.fits(&bbox)) {
                continue;
            }
            let piece = Piece {
                element: Rc::clone(element),
                position: add(raw_position, [0, offset, 0]),
                rotation,
                bbox,
                ground_level_delta: if element.rigid {
                    source.ground_delta - delta
                } else {
                    1
                },
                junctions: Vec::new(),
            };
            self.attach(source, jigsaw, piece, delta);
            return Ok(true);
        }
        Ok(false)
    }
}

/// `JigsawBlock.canAttach`.
fn can_attach(source: &Jigsaw, target: &Jigsaw) -> bool {
    source.front == target.front.opposite()
        && (source.rollable || source.top == target.top)
        && target.name.as_ref().is_none_or(|n| *n == source.target)
}
