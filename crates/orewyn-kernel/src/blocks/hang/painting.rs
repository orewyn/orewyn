//! Which painting an item hangs on a wall.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{PlacedBody, hanging_middle};

use super::{Planned, geometry, hanging, taken};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::tick::State;
use crate::model::item::PaintingKind;

impl State {
    pub(super) fn plan_painting(
        &self,
        chunks: &WorldChunks,
        named: Option<&str>,
        clicked: Pos,
        face: u8,
        random: &mut TickRandom,
    ) -> Result<Option<Planned>, String> {
        if face < 2 {
            return Err("a painting hangs on a wall".to_owned());
        }
        let block = geometry::step(clicked, face, 1);
        let kinds = &self.player_settings.items.paintings;
        let others = taken(chunks, kinds, block, face, true);
        let fits = |k: &&PaintingKind| {
            let cells = geometry::cells(block, face, [k.width, k.height]);
            geometry::holds(chunks, &cells, face) && !cells.iter().any(|c| others.contains(c))
        };
        // The item's variant, or else one of the largest placeable ones that fit.
        let mut best: Vec<&PaintingKind> = kinds
            .iter()
            .filter(|k| named.map_or(k.placeable, |name| *k.name == *name))
            .filter(fits)
            .collect();
        let area = |k: &PaintingKind| u16::from(k.width) * u16::from(k.height);
        let Some(largest) = best.iter().map(|k| area(k)).max() else {
            return Ok(None);
        };
        best.retain(|k| area(k) == largest);
        let count = u32::try_from(best.len()).unwrap_or(u32::MAX);
        let pick = usize::try_from(random.next_below(count)).unwrap_or_default();
        Ok(best.get(pick).map(|kind| {
            let body = PlacedBody::Painting {
                block: block.into(),
                facing: face,
                variant: kind.name.to_string(),
            };
            let size = [kind.width, kind.height];
            let at = hanging_middle(block.into(), face, size);
            let cells = geometry::cells(block, face, size);
            hanging(body, cells, at.into(), face, "painting", random)
        }))
    }
}
