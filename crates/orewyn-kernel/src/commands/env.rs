//! What the commands need from the instance.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_model::Spawns;
use orewyn_model::access::Access;
use orewyn_model::rules::{BorderSlot, RulesSlot};
use orewyn_model::time::ClockSlot;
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
    /// The clock of each world that is saved.
    pub clocks: BTreeMap<String, ClockSlot>,
    /// The game rules of each world that are saved.
    pub rules: BTreeMap<String, RulesSlot>,
    /// The world border of each world that is saved.
    pub borders: BTreeMap<String, BorderSlot>,
    /// The blocks of each block tag (`minecraft:logs`), for the filter of `fill`.
    pub block_tags: Arc<BTreeMap<String, BTreeSet<String>>>,
    /// The block entity type of each block that has one, for the data of `setblock`
    /// and `fill`.
    pub block_entities: Arc<BTreeMap<String, String>>,
    /// Whether operators hear what the console's commands did.
    pub broadcast_console: bool,
    /// Whether operators hear what RCON's commands did.
    pub broadcast_rcon: bool,
    /// The seed of each world that has one.
    pub seeds: BTreeMap<String, i64>,
    /// The ID of a player who has never joined, in offline mode. In online
    /// mode only Mojang knows it.
    pub offline_id: Option<fn(&str) -> Uuid>,
}
