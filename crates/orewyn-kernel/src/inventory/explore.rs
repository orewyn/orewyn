//! The treasure and explorer maps of loot: a structure search and a new map of what it
//! found ([ADR-3185](../../../docs/adr/ADR-3185-loot-searches-for-its-maps-in-the-tick.md)).

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::loot::{Explore, Explored};
use orewyn_shared::world::provider::{Sought, WorldCtx, WorldGenerator};

use crate::kernel::chunks::WorldChunks;
use crate::kernel::maps::{LootMade, MapShelf};
use crate::model::map::{MAX_SCALE, MapData};

/// What one container makes its maps with.
pub(crate) struct Explorer {
    generator: Arc<dyn WorldGenerator>,
    ctx: WorldCtx,
    maps: Arc<MapShelf>,
    from: Pos,
}

impl Explorer {
    /// The explorer of the container at `from`. `None` is for a world without a generator
    /// to search, or an instance that keeps no maps.
    pub(crate) fn new(
        chunks: &WorldChunks,
        maps: Option<&Arc<MapShelf>>,
        from: Pos,
    ) -> Option<Self> {
        let (generator, ctx) = chunks.generator()?;
        let maps = Arc::clone(maps?);
        Some(Self {
            generator,
            ctx,
            maps,
            from,
        })
    }

    /// The explorer as a roll takes it.
    pub(crate) fn lend(&self) -> &dyn Explore {
        self
    }
}

impl core::fmt::Debug for Explorer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Explorer")
            .field("world", &self.ctx.world)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl Explore for Explorer {
    // ponytail: the search runs in the tick, as vanilla's does, once for each container.
    // Upgrade path: search beside the tick when the chunk of the container loads.
    fn map(&self, destination: &str, zoom: i32) -> Option<Explored> {
        let tag = format!("#{}", destination.trim_start_matches('#'));
        let sought = Sought::Structure(&tag);
        let found = self.generator.find(&self.ctx, sought, self.from.into());
        let found = found
            .map_err(|e| tracing::warn!(exception.message = %e, "a map found no structure"))
            .ok()??;
        let at = [found.at.x, found.at.z];
        let scale = u8::try_from(zoom.clamp(0, i32::from(MAX_SCALE))).unwrap_or(MAX_SCALE);
        let mut data = MapData::fresh(&self.ctx.world, at, scale);
        data.unlimited = true;
        let map = self.maps.create(data)?;
        self.maps.of_loot.push(LootMade {
            world: self.ctx.world.clone(),
            map,
            at,
            destination: tag.trim_start_matches('#').to_owned(),
        });
        let at = [at[0], 0, at[1]].into();
        Some(Explored { map, at })
    }
}
