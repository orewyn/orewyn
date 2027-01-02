//! What the blocks take from the reports, as the prepared data file keeps it: only what
//! follows from the vanilla files, before tags and packs
//! ([ADR-2971](../../../../../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).

use std::path::Path;

use super::LoadError;
use crate::vanilla::blocks::biomes::{BlockBiomes, read_biomes};
#[cfg(feature = "instance")]
use crate::vanilla::light::LightProps;
use crate::vanilla::physics::CollisionReport;
use crate::vanilla::reports::BehaviourTable;

/// The reports, from `data/vanilla/<version>`.
pub(crate) const BEHAVIOUR: &str = "reports/behaviour.json";
#[cfg(feature = "instance")]
pub(crate) const LIGHT: &str = "reports/light.json";
pub(crate) const COLLISION: &str = "reports/collision.json";

/// The tables of the three reports and the biome files that the blocks read.
pub(crate) struct BlockTables {
    pub(crate) behaviour: BehaviourTable,
    #[cfg(feature = "instance")]
    pub(crate) light: LightProps,
    pub(crate) collision: CollisionReport,
    pub(crate) biomes: BlockBiomes,
}

impl BlockTables {
    /// Parses the three reports of `data/vanilla/<version>`.
    pub(crate) fn read(vanilla_dir: &Path) -> Result<Self, LoadError> {
        let behaviour = BehaviourTable::from_report;
        Ok(Self {
            behaviour: read_report(vanilla_dir, BEHAVIOUR, behaviour)?,
            #[cfg(feature = "instance")]
            light: read_report(vanilla_dir, LIGHT, LightProps::from_report)?,
            collision: read_report(vanilla_dir, COLLISION, CollisionReport::from_json)?,
            biomes: read_biomes(vanilla_dir),
        })
    }
}

/// Parses the report `name` of `data/vanilla/<version>` with `parse`.
pub(crate) fn read_report<T, E: ToString>(
    vanilla_dir: &Path,
    name: &str,
    parse: impl FnOnce(&str) -> Result<T, E>,
) -> Result<T, LoadError> {
    let path = vanilla_dir.join(name);
    std::fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|text| parse(&text).map_err(|e| e.to_string()))
        .map_err(|reason| LoadError::File { path, reason })
}
