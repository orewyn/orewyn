//! `StructurePlaceSettings`.

use super::processor::Processor;
use crate::vanilla::worldgen::structure::{Mirror, Pos, Rotation};

/// Where the palette choice and the processors that draw take their random numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::vanilla::worldgen::features) enum PlaceRandom {
    /// The decoration random source: features set it in their settings.
    Decoration,
    /// A source seeded with the position: structure pieces set none.
    Position,
}

/// How a template is placed.
#[derive(Clone, Copy)]
pub(in crate::vanilla::worldgen::features) struct Placement<'a> {
    pub(in crate::vanilla::worldgen::features) mirror: Mirror,
    pub(in crate::vanilla::worldgen::features) rotation: Rotation,
    /// The template position that the turn goes around.
    pub(in crate::vanilla::worldgen::features) pivot: Pos,
    /// The inclusive corners outside which nothing is placed.
    pub(in crate::vanilla::worldgen::features) bounds: Option<(Pos, Pos)>,
    pub(in crate::vanilla::worldgen::features) processors: &'a [Processor],
    /// `LiquidSettings.APPLY_WATERLOGGING`: blocks set into water stay waterlogged.
    pub(in crate::vanilla::worldgen::features) waterlogging: bool,
    /// The position that processors compare against.
    pub(in crate::vanilla::worldgen::features) reference: Pos,
    pub(in crate::vanilla::worldgen::features) random: PlaceRandom,
    /// `knownShape`: the placed blocks keep their states. Coded template pieces leave it off,
    /// and each block then takes the shape its neighbours give it.
    pub(in crate::vanilla::worldgen::features) known_shape: bool,
    /// Jigsaws stay as they are, as a jigsaw block's Generate may ask.
    pub(in crate::vanilla::worldgen::features) keep_jigsaws: bool,
}

impl<'a> Placement<'a> {
    /// The settings features start from: turned about the origin, waterlogged, with the
    /// decoration random source.
    pub(in crate::vanilla::worldgen::features) fn new(
        rotation: Rotation,
        processors: &'a [Processor],
    ) -> Self {
        Self {
            mirror: Mirror::None,
            rotation,
            pivot: [0; 3],
            bounds: None,
            processors,
            waterlogging: true,
            reference: [0; 3],
            random: PlaceRandom::Decoration,
            known_shape: true,
            keep_jigsaws: false,
        }
    }

    pub(super) fn allows(&self, pos: Pos) -> bool {
        self.bounds
            .is_none_or(|(min, max)| (0..3).all(|i| (min[i]..=max[i]).contains(&pos[i])))
    }

    /// `StructureTemplate.calculateRelativePosition`: the template position mirrored, then
    /// turned about the pivot.
    pub(in crate::vanilla::worldgen::features) fn transform(&self, pos: Pos) -> Pos {
        let [x, y, z] = self.mirror.apply(pos);
        let [dx, _, dz] = self
            .rotation
            .apply([x - self.pivot[0], y, z - self.pivot[2]]);
        [dx + self.pivot[0], y, dz + self.pivot[2]]
    }
}
