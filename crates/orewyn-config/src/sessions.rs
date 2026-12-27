//! Who stays connected and what the server list shows: the vanilla settings
//! that the management protocol also changes.

use crate::config::ConfigError;
use crate::config::file::ConfigFile;
use crate::config::settings::value;

/// The settings, as [`ConfigFile`] documents each.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    missing_docs,
    reason = "each field is documented on ConfigFile and in KEYS"
)]
pub struct SessionRules {
    pub enforce_whitelist: bool,
    pub enable_status: bool,
    pub hide_online_players: bool,
    pub player_idle_timeout: u32,
    pub op_permission_level: u8,
}

pub(crate) fn settings(f: &ConfigFile) -> Result<SessionRules, ConfigError> {
    if f.op_permission_level > 4 {
        return Err(value("op-permission-level", "a level is 0 to 4"));
    }
    Ok(SessionRules {
        enforce_whitelist: f.enforce_whitelist,
        enable_status: f.enable_status,
        hide_online_players: f.hide_online_players,
        player_idle_timeout: f.player_idle_timeout,
        op_permission_level: f.op_permission_level,
    })
}
