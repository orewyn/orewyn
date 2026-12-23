//! Which worlds the portals of a world lead to: the dimensions of one vanilla save belong
//! together, as worlds that share a `storage` and a `path` do
//! ([ADR 0620](../../../docs/adr/0620-portals-travel-in-the-kernel.md)).

use std::path::Path;

use orewyn_config::WorldDef;
use orewyn_kernel::PortalLinks;
use orewyn_world::DimensionType;

/// The links of `world` among `worlds`.
pub(crate) fn of(world: &WorldDef, worlds: &[WorldDef]) -> PortalLinks {
    let save = |w: &WorldDef| {
        Some((
            w.storage.clone()?,
            Path::new(&w.path).components().collect(),
        ))
    };
    let sibling = |dimension: &str| {
        let own: Option<(String, std::path::PathBuf)> = save(world);
        let found = worlds
            .iter()
            .find(|w| w.dimension == dimension && own.is_some() && save(w) == own);
        found.map(|w| w.id.clone())
    };
    match world.dimension.as_str() {
        DimensionType::OVERWORLD => PortalLinks {
            nether: sibling(DimensionType::THE_NETHER),
            end: sibling(DimensionType::THE_END),
        },
        DimensionType::THE_NETHER => PortalLinks {
            nether: sibling(DimensionType::OVERWORLD),
            end: None,
        },
        _ => PortalLinks {
            nether: None,
            end: sibling(DimensionType::OVERWORLD),
        },
    }
}
