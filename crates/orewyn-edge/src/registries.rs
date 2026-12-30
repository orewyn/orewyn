//! The registries and tags sent in the configuration state.

use crate::protocol::generated::configuration::clientbound::{RegistryData, UpdateTags};
use crate::protocol::generated::types::{RegistryEntry, RegistryTags, TagEntries};
use crate::protocol::{Identifier, PrefixedVec, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Framed;
use crate::model::{RegistrySync, Tags};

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
    /// The entry names of every synchronised registry, for entity data that
    /// names one; a name's position is its registry ID.
    pub entries: Vec<(String, Vec<String>)>,
    /// The tags of the last packet, which a move in play sends again.
    pub tags: Tags,
}

fn id(s: &str) -> Result<Identifier, EdgeError> {
    Identifier::new(s).map_err(|e| EdgeError::Setup(format!("bad identifier {s:?}: {e}")))
}

pub(crate) fn list<T>(items: Vec<T>, what: &str) -> Result<PrefixedVec<T>, EdgeError> {
    PrefixedVec::new(items).map_err(|_| EdgeError::Setup(format!("too many {what}")))
}

/// The tags of `UpdateTags`, in the configuration and in the play state.
pub(crate) fn registry_tags(tags: &Tags) -> Result<PrefixedVec<RegistryTags>, EdgeError> {
    let tags = tags
        .iter()
        .map(|(registry, tags)| {
            let tags = tags
                .iter()
                .map(|(name, ids)| {
                    Ok(TagEntries {
                        name: id(name)?,
                        entries: list(ids.iter().copied().map(VarInt).collect(), "tag entries")?,
                    })
                })
                .collect::<Result<Vec<_>, EdgeError>>()?;
            Ok(RegistryTags {
                registry: id(registry)?,
                tags: list(tags, "tags")?,
            })
        })
        .collect::<Result<Vec<_>, EdgeError>>()?;
    list(tags, "tag registries")
}

impl SyncPackets {
    /// Whether a client that got `self` holds what `other` would send.
    pub(crate) fn same(&self, other: &Self) -> bool {
        let (ours, theirs) = (self.registry_packets(), other.registry_packets());
        self.entries == other.entries
            && ours.len() == theirs.len()
            && ours.iter().zip(theirs).all(|(a, b)| a.same(b))
    }

    /// All but the last packet, the tags, which a client can take in play.
    fn registry_packets(&self) -> &[Framed<marker::Configuration>] {
        self.packets
            .split_last()
            .map_or(&[], |(_, registries)| registries)
    }

    /// The registry ID of a painting variant; the first for a name that the data does not
    /// The ID of an entry of `minecraft:<registry>`; 0 for an unknown one.
    pub(crate) fn entry(&self, registry: &str, name: &str) -> i32 {
        let of = |(id, _): &&(String, Vec<String>)| id.strip_prefix("minecraft:") == Some(registry);
        let found = self.entries.iter().find(of);
        let name = |n: &String| {
            n.strip_prefix("minecraft:").unwrap_or(n)
                == name.strip_prefix("minecraft:").unwrap_or(name)
        };
        found
            .and_then(|(_, entries)| entries.iter().position(name))
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or_default()
    }

    /// Builds the packets for connections that compress from `threshold`
    /// bytes on. Vanilla's entries are sent without data: the client takes it from
    /// the vanilla core pack it knows. Added entries are sent with theirs.
    pub(crate) fn build(sync: &RegistrySync, threshold: Option<usize>) -> Result<Self, EdgeError> {
        let registries: Vec<RegistryData> = sync
            .registries
            .iter()
            .map(|(name, entries)| {
                let entries = entries
                    .iter()
                    .map(|e| {
                        let data = sync.data.get(&(name.clone(), e.clone()));
                        Ok(RegistryEntry {
                            id: id(e)?,
                            data: data.cloned(),
                        })
                    })
                    .collect::<Result<Vec<_>, EdgeError>>()?;
                Ok(RegistryData {
                    registry: id(name)?,
                    entries: list(entries, "registry entries")?,
                })
            })
            .collect::<Result<_, EdgeError>>()?;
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
            registries: registry_tags(&sync.tags)?,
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
            entries: sync.registries.clone(),
            tags: sync.tags.clone(),
        })
    }
}
