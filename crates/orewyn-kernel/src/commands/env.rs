//! What the commands need from the instance.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::model::access::Access;
use crate::model::pregen::SavedRuns;
use crate::model::rules::{BorderSlot, RulesSlot, WeatherSlot};
use crate::model::tickets::SavedTickets;
use crate::model::time::ClockSlot;
use crate::model::values::SavedValues;
use crate::model::{Directory, Spawns};
use uuid::Uuid;

/// The settings of the commands and what they act on.
#[derive(Debug, Clone, Default)]
pub struct CommandEnv {
    /// Whether a recording runs again: what a thread answered is then taken when it was.
    pub replaying: bool,
    /// Who holds the connections of the players.
    pub connections: Connections,
    /// The functions and function tags of the default world's data packs.
    pub functions: Arc<crate::model::function::Functions>,
    /// The config's `function-permission-level`; `None` is vanilla's default of 2.
    pub function_level: Option<u8>,
    /// The commands that the admin turned off, by name, whoever provides them.
    pub disabled: BTreeSet<String>,
    /// The built-in commands that this instance does not have. A plugin may still
    /// provide one.
    pub absent: BTreeSet<String>,
    /// Levels that the admin gives named permissions.
    pub permissions: BTreeMap<String, u8>,
    /// The operators, bans and whitelist.
    pub access: Arc<Access>,
    /// Takes what this instance says to the other game instances of the
    /// cluster; `None` without a service instance.
    pub cluster: Option<tokio::sync::mpsc::Sender<crate::model::ClusterSaid>>,
    /// Spawn points that `setworldspawn` moved.
    pub spawns: Spawns,
    /// The tags that a reload of the data packs gives to the clients that join.
    pub tags: crate::model::LiveTags,
    /// The clock of each world that is saved.
    pub clocks: BTreeMap<String, ClockSlot>,
    /// The game rules of each world that are saved.
    pub rules: BTreeMap<String, RulesSlot>,
    /// The world border of each world that is saved.
    pub borders: BTreeMap<String, BorderSlot>,
    /// The weather of each world that is saved.
    pub weather: BTreeMap<String, WeatherSlot>,
    /// The chunk tickets of each world that is saved.
    pub tickets: BTreeMap<String, Arc<dyn SavedTickets>>,
    /// Where the values that plugins store on each saved world are kept.
    pub world_values: BTreeMap<String, Arc<dyn SavedValues>>,
    /// Where the runs of `pregenerate` are kept; `None` keeps them until the instance stops.
    pub pregeneration: Option<Arc<dyn SavedRuns>>,
    /// The backups of the worlds; `None` makes none.
    pub backups: Option<Arc<dyn crate::model::backup::BackupStore>>,
    /// The blocks of each block tag (`minecraft:logs`), for the filter of `fill`.
    pub block_tags: Arc<BTreeMap<String, BTreeSet<String>>>,
    /// The block entity type of each block that has one, for the data of `setblock`
    /// and `fill`.
    pub block_entities: Arc<BTreeMap<String, String>>,
    /// What reads the item components of `give`; `None` keeps them as written.
    pub components: Option<Arc<dyn crate::model::item::ComponentRules>>,
    /// The names of the dialog registry in the order the client numbers them.
    pub dialogs: Arc<[String]>,
    /// The dialogs of each dialog tag, of vanilla and of the data packs.
    pub dialog_tags: Arc<BTreeMap<String, Vec<String>>>,
    /// The entity types of each entity type tag (`minecraft:raiders`), for `type=#`.
    pub entity_tags: Arc<BTreeMap<String, BTreeSet<String>>>,
    /// The point of interest types of each of their tags (`minecraft:village`).
    pub poi_tags: Arc<BTreeMap<String, BTreeSet<String>>>,
    /// The names of the biome registry in the order of their IDs, for `execute if biome`.
    pub biomes: Arc<[String]>,
    /// The biomes of each biome tag.
    pub biome_tags: Arc<BTreeMap<String, BTreeSet<String>>>,
    /// Whether operators hear what the console's commands did.
    pub broadcast_console: bool,
    /// Whether operators hear what RCON's commands did.
    pub broadcast_rcon: bool,
    /// The commit that the instance is built from, for `version`.
    pub commit: &'static str,
    /// The seed of each world that has one.
    pub seeds: BTreeMap<String, i64>,
    /// The ID of a player who has never joined, in offline mode. In online
    /// mode only Mojang knows it.
    pub offline_id: Option<fn(&str) -> Uuid>,
    /// Who a name belongs to, in online mode.
    pub directory: Option<Arc<dyn Directory>>,
}

/// Who holds the connections of the players.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Connections {
    /// This instance does.
    #[default]
    Here,
    /// A proxy does, as on a game instance of a cluster.
    Proxy,
}

/// The built-in commands that change a game, which `vanilla:commands` turns off.
/// `version` stays, though a plugin may replace it.
pub fn game_commands() -> impl Iterator<Item = String> {
    let all = super::builtin::ALL.iter().map(|b| b.name);
    all.filter(|name| !crate::model::command::OPERATING.contains(name) && *name != "version")
        .map(str::to_owned)
}
