//! The teams of `host:scoreboard`
//! ([ADR-0742](../../../../docs/adr/ADR-0742-the-instance-keeps-the-teams.md)).

use crate::kernel::Worlds;
use crate::model::scoreboard::{self, Scoreboard, Team, TeamChange};
use crate::model::team_color_index;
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
        ("teams", []) => {
            let mut out = Vec::new();
            for (name, team) in teams.all() {
                packed(&mut out, name, team);
            }
            Value::Bytes(out)
        }
        ("team-of", [Value::Str(who)]) => Value::Str(teams.of(who).unwrap_or_default().to_owned()),
        ("team-members", [Value::Str(team)]) => {
            let mut out = Vec::new();
            for member in teams.members(team) {
                pack(&mut out, member);
            }
            Value::Bytes(out)
        }
        (f, _) => return Err(bad(f)),
    })
}

/// The name, the title, prefix and suffix as plain text, the colour, the two rules and one
/// byte with 1 for friendly fire and 2 for seeing invisible members.
fn packed(out: &mut Vec<u8>, name: &str, team: &Team) {
    pack(out, name);
    for text in [&team.title, &team.prefix, &team.suffix] {
        pack(out, &text.to_plain());
    }
    pack(out, &team.color);
    pack(out, team.rules.name_tags.name());
    pack(out, team.rules.collision.name());
    out.push(u8::from(team.friendly_fire) | u8::from(team.rules.see_invisible) << 1);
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
            };
            TeamChange::Set(named(name)?, Box::new(team))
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
