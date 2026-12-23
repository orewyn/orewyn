//! The access lists and what the commands of the kernel need from the config.

use std::sync::Arc;

use anyhow::Context as _;
use orewyn_config::{Config, Mode};
use orewyn_kernel::CommandEnv;
use orewyn_model::Spawns;
use orewyn_model::access::{Access, AccessFiles};

/// Reads the access lists of the config.
///
/// # Errors
///
/// A list cannot be read or is not in the vanilla format.
pub(crate) fn access(config: &Config) -> anyhow::Result<Access> {
    let files = AccessFiles {
        ops: config.ops_file.clone(),
        whitelist: config.whitelist_file.clone(),
        banned_players: config.banned_players_file.clone(),
        banned_ips: config.banned_ips_file.clone(),
    };
    Access::load(files, config.white_list).context("reading the access lists")
}

/// The command settings of an instance.
pub(crate) fn env(config: &Config, access: Arc<Access>) -> CommandEnv {
    let offline: fn(&str) -> uuid::Uuid = orewyn_net::auth::offline_uuid;
    CommandEnv {
        disabled: config.commands.disabled.iter().cloned().collect(),
        permissions: config.commands.permissions.clone(),
        access,
        spawns: Spawns::default(),
        time_folders: config
            .worlds
            .worlds
            .iter()
            .filter(|w| w.storage.is_some())
            .map(|w| (w.id.clone(), w.path.clone().into()))
            .collect(),
        read_only_worlds: config
            .worlds
            .worlds
            .iter()
            .filter(|w| w.read_only)
            .map(|w| w.id.clone())
            .collect(),
        seeds: std::collections::BTreeMap::new(),
        offline_id: (config.mode == Mode::Offline).then_some(offline),
    }
}
