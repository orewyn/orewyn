//! Which worlds the portals of a world lead to. An overworld leads to the worlds that its
//! `nether` and `end` name, or else to the ones with its `storage` and `path`, which are the
//! dimensions of one vanilla save; the way back is the same link reversed
//! ([ADR-0228](../../../docs/adr/ADR-0228-portals-travel-in-the-kernel.md)).

use std::path::{Path, PathBuf};

use crate::config::WorldDef;
use crate::kernel::PortalLinks;
use orewyn_shared::world::DimensionType;

/// The storage and the folder of `w`: worlds with the same ones are the dimensions of one save.
pub(crate) fn save(w: &WorldDef) -> Option<(&str, PathBuf)> {
    let storage = w.storage.as_deref()?;
    Some((storage, Path::new(&w.path).components().collect()))
}

/// The world of `dimension` that the portals of `overworld` lead to.
fn linked<'a>(overworld: &'a WorldDef, dimension: &str, worlds: &'a [WorldDef]) -> Option<&'a str> {
    let named = if dimension == DimensionType::THE_NETHER {
        &overworld.nether
    } else {
        &overworld.end
    };
    named.as_deref().or_else(|| {
        let own = save(overworld)?;
        let found = worlds
            .iter()
            .find(|w| w.dimension == dimension && save(w).as_ref() == Some(&own));
        found.map(|w| w.id.as_str())
    })
}

/// The links of `world` among `worlds`, those of the config: plugins hear where a travel would
/// lead, and run it.
pub(crate) fn of(world: &WorldDef, worlds: &[WorldDef]) -> PortalLinks {
    let forward = |dimension| linked(world, dimension, worlds).map(str::to_owned);
    let back = |dimension| {
        let found = worlds.iter().find(|w| {
            w.dimension == DimensionType::OVERWORLD
                && linked(w, dimension, worlds) == Some(&world.id)
        });
        found.map(|w| w.id.clone())
    };
    match world.dimension.as_str() {
        DimensionType::OVERWORLD => PortalLinks {
            nether: forward(DimensionType::THE_NETHER),
            end: forward(DimensionType::THE_END),
        },
        DimensionType::THE_NETHER => PortalLinks {
            nether: back(DimensionType::THE_NETHER),
            end: None,
        },
        _ => PortalLinks {
            nether: None,
            end: back(DimensionType::THE_END),
        },
    }
}
