//! Light after block changes: vanilla's decrease queue, then its increase queue, on the light
//! that the chunks already have
//! ([ADR-0215](../../../../../docs/adr/ADR-0215-block-changes-update-light-with-queues.md)).
//!
//! A change first takes away all light that may have come through the changed cell, then lets
//! the light around the hole and the sources in it spread again. The work follows the light
//! that changes, not the size of the chunks.

mod area;
mod flow;
mod sky;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{Chunk, LightSection};

use crate::vanilla::light::props::LightProps;

use area::Area;
use flow::Flow;

/// The light sections that differ after the blocks at `changed` changed. `chunks` hold the new
/// blocks and the old light; a chunk that is not given is a wall.
pub fn update(props: &LightProps, chunks: &[&Chunk], changed: &[Pos]) -> Vec<LightSection> {
    let Some(first) = chunks.first() else {
        return Vec::new();
    };
    let mut area = Area::new(props, first.dimension, chunks);
    let changed: Vec<Pos> = changed
        .iter()
        .copied()
        .filter(|p| area.cell(*p).is_some())
        .collect();
    if first.dimension.sky_light {
        let mut sky = Flow::new(true);
        sky::seed(&mut area, &mut sky, &changed);
        sky.run(&mut area);
    }
    let mut block = Flow::new(false);
    for &pos in &changed {
        if let Some(cell) = area.cell(pos) {
            block.take_away(&mut area, cell);
            block.emit(&mut area, cell);
        }
    }
    block.run(&mut area);
    area.finish()
}
