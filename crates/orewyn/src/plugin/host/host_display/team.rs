//! The team calls of `host:display`.

use crate::kernel::Sender;
use crate::model::{PlayerCommand, team_color_index};
use crate::plugin::contracts::ContractError;

use super::{failed, text};

/// The client's name of a plugin's team: the plugin's hash, then the name,
/// so two plugins never share a team.
pub(super) fn team_name(by: &Sender<'_>, team: &str) -> Result<String, ContractError> {
    if team.is_empty() || team.len() > 32 {
        return Err(failed("a team name has 1 to 32 bytes"));
    }
    #[allow(clippy::cast_possible_truncation, reason = "a short tag is enough")]
    let tag = crate::model::hash_bytes(by.plugin.as_bytes()) as u32;
    Ok(format!("{tag:08x}_{team}"))
}

pub(super) fn team(
    by: &Sender<'_>,
    team: &str,
    [prefix, suffix]: [&[u8]; 2],
    color: &str,
    members: &str,
) -> Result<PlayerCommand, ContractError> {
    if !color.is_empty() && team_color_index(color).is_none() {
        return Err(failed(format!("no team colour `{color}`")));
    }
    Ok(PlayerCommand::Team {
        name: team_name(by, team)?,
        prefix: text(prefix)?,
        suffix: text(suffix)?,
        color: color.to_owned(),
        members: members
            .lines()
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .collect(),
    })
}
