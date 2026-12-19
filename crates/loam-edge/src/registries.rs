//! The registries and tags sent in the configuration state.

use loam_protocol::generated::configuration::clientbound::{RegistryData, UpdateTags};
use loam_protocol::generated::types::{RegistryEntry, RegistryTags, TagEntries};
use loam_protocol::{Identifier, PrefixedVec, VarInt};

use crate::error::EdgeError;

/// One tag: its name and the IDs of its entries.
pub type Tag = (String, Vec<i32>);

/// The synchronized registries and the networked tags, as the instance
/// reads them from the vanilla data.
#[derive(Debug, Clone, Default)]
pub struct RegistrySync {
    /// Each synchronized registry with its entry names, in the order the
    /// client numbers them.
    pub registries: Vec<(String, Vec<String>)>,
    /// Each registry with tags, and each tag with its entry IDs.
    pub tags: Vec<(String, Vec<Tag>)>,
}

/// The packets, built once at start.
#[derive(Debug)]
pub(crate) struct SyncPackets {
    pub registries: Vec<RegistryData>,
    pub tags: UpdateTags,
    /// The ID of `minecraft:overworld` in the dimension type registry.
    pub overworld_type: i32,
}

fn id(s: &str) -> Result<Identifier, EdgeError> {
    Identifier::new(s).map_err(|e| EdgeError::Setup(format!("bad identifier {s:?}: {e}")))
}

fn list<T>(items: Vec<T>, what: &str) -> Result<PrefixedVec<T>, EdgeError> {
    PrefixedVec::new(items).map_err(|_| EdgeError::Setup(format!("too many {what}")))
}

impl SyncPackets {
    /// Builds the packets. The entries are sent without data: the client
    /// takes it from the vanilla core pack it knows.
    pub(crate) fn build(sync: &RegistrySync) -> Result<Self, EdgeError> {
        let registries = sync
            .registries
            .iter()
            .map(|(name, entries)| {
                let entries = entries
                    .iter()
                    .map(|e| {
                        Ok(RegistryEntry {
                            id: id(e)?,
                            data: None,
                        })
                    })
                    .collect::<Result<Vec<_>, EdgeError>>()?;
                Ok(RegistryData {
                    registry: id(name)?,
                    entries: list(entries, "registry entries")?,
                })
            })
            .collect::<Result<_, EdgeError>>()?;
        let tags = sync
            .tags
            .iter()
            .map(|(registry, tags)| {
                let tags = tags
                    .iter()
                    .map(|(name, ids)| {
                        Ok(TagEntries {
                            name: id(name)?,
                            entries: list(
                                ids.iter().copied().map(VarInt).collect(),
                                "tag entries",
                            )?,
                        })
                    })
                    .collect::<Result<Vec<_>, EdgeError>>()?;
                Ok(RegistryTags {
                    registry: id(registry)?,
                    tags: list(tags, "tags")?,
                })
            })
            .collect::<Result<Vec<_>, EdgeError>>()?;
        let overworld_type = sync
            .registries
            .iter()
            .find(|(name, _)| name == "minecraft:dimension_type")
            .and_then(|(_, entries)| entries.iter().position(|e| e == "minecraft:overworld"))
            .and_then(|i| i32::try_from(i).ok())
            .ok_or_else(|| EdgeError::Setup("no minecraft:overworld dimension type".into()))?;
        Ok(Self {
            overworld_type,
            registries,
            tags: UpdateTags {
                registries: list(tags, "tag registries")?,
            },
        })
    }
}
