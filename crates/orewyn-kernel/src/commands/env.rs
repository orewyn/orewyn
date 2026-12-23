//! What the commands need from the instance.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_model::Spawns;
use orewyn_model::access::Access;
use uuid::Uuid;

/// The settings of the commands and what they act on.
#[derive(Debug, Clone, Default)]
pub struct CommandEnv {
    /// Built-in commands that are turned off, by name.
    pub disabled: BTreeSet<String>,
    /// Levels that the admin gives named permissions.
    pub permissions: BTreeMap<String, u8>,
    /// The operators, bans and whitelist.
    pub access: Arc<Access>,
    /// Spawn points that `setworldspawn` moved.
    pub spawns: Spawns,
    /// The folder of each world that is saved, where its time is kept.
    pub time_folders: BTreeMap<String, std::path::PathBuf>,
    /// The worlds whose time is read from their folder and never written back.
    pub read_only_worlds: BTreeSet<String>,
    /// The seed of each world that has one.
    pub seeds: BTreeMap<String, i64>,
    /// The ID of a player who has never joined, in offline mode. In online
    /// mode only Mojang knows it.
    pub offline_id: Option<fn(&str) -> Uuid>,
}
