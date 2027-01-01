//! The synchronized registries of the vanilla data, which worlds are made from
//! and the edge sends to clients.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::wire::Nbt;

/// One tag: its name and the IDs of its entries.
pub type Tag = (String, Vec<i32>);

/// `network.json`: the synchronized registries in vanilla order and the networked tags.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkData {
    /// Each synchronized registry with its entry names, in the order the client numbers
    /// them.
    pub registries: Vec<(String, Vec<String>)>,
    /// Each registry with tags, and each tag with its entry IDs.
    pub tags: Vec<(String, Vec<Tag>)>,
}

/// `reports/registries.json`: every registry, each with its names and protocol IDs, in the
/// order of the report.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryReport(pub Vec<(String, Vec<(String, i32)>)>);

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
    /// Each block with the names of its properties. Item components name them.
    pub block_properties: BTreeMap<String, BTreeSet<String>>,
    /// The data of the entries that packs add, by registry and ID. Vanilla's have none, as
    /// the client knows them.
    pub data: BTreeMap<(String, String), Nbt>,
}
