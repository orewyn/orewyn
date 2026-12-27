//! The tags that configuration sends.

use crate::protocol::generated::configuration::clientbound::UpdateTags;

/// The tags of one registry: each with the IDs of its entries.
pub type TagsOfRegistry = Vec<(String, Vec<i32>)>;

pub(super) fn read(packet: &UpdateTags) -> Vec<(String, TagsOfRegistry)> {
    let registries = packet.registries.iter();
    registries
        .map(|r| {
            let tags = r.tags.iter().map(|t| {
                let ids = t.entries.iter().map(|id| id.0).collect();
                (t.name.to_string(), ids)
            });
            (r.registry.to_string(), tags.collect())
        })
        .collect()
}
