//! The registries and tags sent in the configuration state.

use crate::protocol::generated::configuration::clientbound::{RegistryData, UpdateTags};
use crate::protocol::generated::types::{RegistryEntry, RegistryTags, TagEntries};
use crate::protocol::{Identifier, PrefixedVec, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Framed;

/// One tag: its name and the IDs of its entries.
pub type Tag = (String, Vec<i32>);

/// The synchronized registries and the networked tags, as the instance
/// reads them from the vanilla data.
#[derive(Debug, Clone, Default)]
pub struct RegistrySync {
    /// Each synchronized registry with its entry names, in the order the
    /// client numbers them.
    pub registries: Vec<(String, Vec<String>)>,
    /// Each registry that the client has built in, with its entry names in the order of
    /// their IDs. Item components name entries of them.
    pub builtin: Vec<(String, Vec<String>)>,
    /// Each registry with tags, and each tag with its entry IDs.
    pub tags: Vec<(String, Vec<Tag>)>,
}

/// The packets, built once at start.
#[derive(Debug)]
pub(crate) struct SyncPackets {
    /// The registries and then the tags, framed once: they are the same
    /// bytes for every client, and compressing them is most of a login.
    pub packets: Vec<Framed<marker::Configuration>>,
    /// The dimension type names; a name's position is its registry ID.
    pub dimension_types: Vec<String>,
    /// The damage type names; a name's position is its registry ID.
    pub damage_types: Vec<String>,
}

fn id(s: &str) -> Result<Identifier, EdgeError> {
    Identifier::new(s).map_err(|e| EdgeError::Setup(format!("bad identifier {s:?}: {e}")))
}

fn list<T>(items: Vec<T>, what: &str) -> Result<PrefixedVec<T>, EdgeError> {
    PrefixedVec::new(items).map_err(|_| EdgeError::Setup(format!("too many {what}")))
}

impl SyncPackets {
    /// Builds the packets for connections that compress from `threshold`
    /// bytes on. The entries are sent without data: the client takes it from
    /// the vanilla core pack it knows.
    pub(crate) fn build(sync: &RegistrySync, threshold: Option<usize>) -> Result<Self, EdgeError> {
        let registries: Vec<RegistryData> = sync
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
        let dimension_types = sync
            .registries
            .iter()
            .find(|(name, _)| name == "minecraft:dimension_type")
            .map(|(_, entries)| entries.clone())
            .ok_or_else(|| EdgeError::Setup("no dimension type registry".into()))?;
        let damage_types = sync
            .registries
            .iter()
            .find(|(name, _)| name == "minecraft:damage_type")
            .map(|(_, entries)| entries.clone())
            .unwrap_or_default();
        let tags = UpdateTags {
            registries: list(tags, "tag registries")?,
        };
        let mut packets: Vec<_> = registries
            .iter()
            .map(|r| Framed::new(r, threshold))
            .collect();
        packets.push(Framed::new(&tags, threshold));
        Ok(Self {
            packets,
            dimension_types,
            damage_types,
        })
    }
}
