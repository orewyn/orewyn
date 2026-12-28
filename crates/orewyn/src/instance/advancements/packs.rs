//! The advancements of the data packs, over vanilla's
//! ([ADR-0708](../../../docs/adr/ADR-0708-data-packs-give-what-vanilla-reloads.md)).

use orewyn_datapack::Changes;

use super::checks;
use crate::model::item::ItemData;
use crate::vanilla::progress::Id;
use crate::vanilla::progress::catalogue::Source;

/// `source` with what the packs change. One that cannot be loaded is named in the log and
/// left out, and vanilla's of its name does not come back.
pub(super) fn over(source: Source, items: &ItemData, changes: &Changes) -> Source {
    let given: Vec<_> = changes
        .iter()
        .filter_map(|(name, json)| {
            let id = Id::parse(name).ok()?;
            let json = json.as_ref().filter(|json| {
                let read = checks::readable(&source, items, &id, json);
                if let Err(why) = &read {
                    tracing::warn!(
                        minecraft.advancement.id = %id,
                        exception.message = %why,
                        "an advancement of a data pack is left out"
                    );
                }
                read.is_ok()
            });
            Some((id, json))
        })
        .collect();
    source.replaced(given)
}
