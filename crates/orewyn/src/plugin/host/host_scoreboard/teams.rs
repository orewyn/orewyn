//! The teams of `host:scoreboard`
//! ([ADR-0742](../../../../docs/adr/ADR-0742-the-instance-keeps-the-teams.md)).

use crate::kernel::Worlds;
use crate::model::board::Who;
use crate::model::scoreboard::{self, Scoreboard, Team, TeamChange, Teams};
use crate::model::{Text, team_color_index};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_display::board::rules;
use crate::plugin::host::host_items;

use super::{holder, pack};

/// Answers one call of `host:scoreboard/read` about teams.
pub(super) fn read(
    board: &Scoreboard,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let teams = board.teams();
    Ok(match (function, args) {
        ("teams", []) => list(teams, |t| t.to_plain().into_bytes()),
        ("styled-teams", []) => list(teams, Text::to_wire),
        ("team-of", [Value::Str(who)]) => Value::Str(teams.of(who).unwrap_or_default().to_owned()),
        ("death-messages", [Value::Str(team)]) => {
            let found = teams.all().find(|(name, _)| *name == team);
            let who = found.map_or("", |(_, t)| t.death_messages.name());
            Value::Str(who.to_owned())
        }
        ("team-members", [Value::Str(team)]) => {
            let mut out = Vec::new();
            for member in teams.members(team) {
                pack(&mut out, member.as_bytes());
            }
            Value::Bytes(out)
        }
        (f, _) => return Err(bad(f)),
    })
}

/// The teams, packed: the name, the title, prefix and suffix as `text` writes them, the
/// colour, the two rules and one byte with 1 for friendly fire and 2 for seeing invisible
/// members.
fn list(teams: &Teams, text: impl Fn(&Text) -> Vec<u8>) -> Value {
    let mut out = Vec::new();
    for (name, team) in teams.all() {
        pack(&mut out, name.as_bytes());
        for part in [&team.title, &team.prefix, &team.suffix] {
            pack(&mut out, &text(part));
        }
        pack(&mut out, team.color.as_bytes());
        pack(&mut out, team.rules.name_tags.name().as_bytes());
        pack(&mut out, team.rules.collision.name().as_bytes());
        out.push(u8::from(team.friendly_fire) | u8::from(team.rules.see_invisible) << 1);
    }
    Value::Bytes(out)
}

fn named(name: &str) -> Result<String, ContractError> {
    scoreboard::team_name(name).map_err(failed)?;
    Ok(name.to_owned())
}

/// The change of the teams that a call of `host:scoreboard/write` asks for.
pub(super) fn change(
    worlds: &Worlds,
    function: &str,
    args: &[Value],
) -> Result<TeamChange, ContractError> {
    Ok(match (function, args) {
        (
            "set-team",
            [
                Value::Str(name),
                Value::Bytes(title),
                Value::Bytes(prefix),
                Value::Bytes(suffix),
                Value::Str(color),
                Value::Str(name_tags),
                Value::Str(collision),
                Value::Bool(friendly_fire),
                Value::Bool(see_invisible),
            ],
        ) => {
            if !color.is_empty() && team_color_index(color).is_none() {
                return Err(failed(format!("no team colour `{color}`")));
            }
            let items = worlds.item_data().unwrap_or_default();
            let text = |bytes: &[u8]| host_items::text(&items.table, bytes);
            let team = Team {
                title: text(title)?,
                prefix: text(prefix)?,
                suffix: text(suffix)?,
                color: color.clone(),
                friendly_fire: *friendly_fire,
                rules: rules(name_tags, collision, *see_invisible)?,
                // A team that is there keeps its own.
                death_messages: Who::default(),
            };
            TeamChange::Set(named(name)?, Box::new(team))
        }
        ("set-death-messages", [Value::Str(name), Value::Str(rule)]) => {
            let who = Who::parse(rule).ok_or_else(|| failed(format!("no rule `{rule}`")))?;
            TeamChange::DeathMessages(named(name)?, who)
        }
        ("remove-team", [Value::Str(name)]) => TeamChange::Remove(named(name)?),
        ("join-team", [Value::Str(team), Value::Str(who)]) => TeamChange::Join {
            team: named(team)?,
            holder: holder(who)?,
        },
        ("leave-team", [Value::Str(who)]) => TeamChange::Leave(holder(who)?),
        (f, _) => return Err(bad(f)),
    })
}
