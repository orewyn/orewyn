//! The statistics that the registry report names.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;

use super::files;
use crate::model::statistics::{StatIds, StatKeys, StatType};

/// The statistics that there are, when the data has the registry report.
pub(crate) fn statistic_keys(data_dir: &Path) -> Option<Arc<StatIds>> {
    match statistic_ids(data_dir) {
        Ok(ids) => Some(Arc::new(ids)),
        Err(why) => {
            tracing::warn!(exception.message = %why, "plugins get no statistics");
            None
        }
    }
}

/// The registry IDs that statistics are sent with.
pub(super) fn statistic_ids(data_dir: &Path) -> anyhow::Result<StatIds> {
    let report = files::report(data_dir)?;
    let entries = |registry: &str| -> anyhow::Result<StatKeys> {
        Ok(files::entries_of(&report, registry)?
            .iter()
            .cloned()
            .collect())
    };
    let types: BTreeMap<_, _> = files::entries_of(&report, "minecraft:stat_type")?
        .iter()
        .cloned()
        .collect();
    let mut ids = StatIds::default();
    let mut read: BTreeMap<&str, Arc<StatKeys>> = BTreeMap::new();
    for kind in StatType::ALL {
        let name = format!("minecraft:{}", kind.name());
        let id = types.get(&name);
        ids.types.insert(
            kind,
            *id.with_context(|| format!("the registry report has no {name} statistic type"))?,
        );
        let registry = kind.key_registry();
        let keys = if let Some(keys) = read.get(registry) {
            Arc::clone(keys)
        } else {
            let keys = Arc::new(entries(registry)?);
            read.insert(registry, Arc::clone(&keys));
            keys
        };
        ids.keys.insert(kind, keys);
    }
    Ok(ids)
}
