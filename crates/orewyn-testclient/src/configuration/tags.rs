//! The tags that configuration sends.

use crate::protocol::generated::configuration::clientbound::UpdateTags;

/// The entries of one registry in order, with the data of those that have some.
pub type Entries = Vec<(String, Option<crate::protocol::Nbt>)>;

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
