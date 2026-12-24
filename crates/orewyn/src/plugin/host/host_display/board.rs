//! The sidebar, team and score calls of `host:display`
//! ([ADR i0517](../../../../docs/adr/i0517-scores-and-team-rules.md)).

use crate::kernel::{Sender, Worlds};
use crate::model::board::{BoardCommand, ScoreSlot, TeamRules, Who};
use crate::model::{PlayerCommand, Text};
use crate::plugin::contracts::{ContractError, Value};

use super::{failed, text, texts};

/// The most lines the sidebar shows.
const SIDEBAR_LINES: usize = 15;

/// The most players one call gives a number.
const SCORES: usize = 1024;

const TEAM_COLORS: [&str; 16] = [
    "black",
    "dark_blue",
    "dark_green",
    "dark_aqua",
    "dark_red",
    "dark_purple",
    "gold",
    "gray",
    "dark_gray",
    "blue",
    "green",
    "aqua",
    "red",
    "light_purple",
    "yellow",
    "white",
];

/// The command of a sidebar, team or score call; `None` for another function.
pub(super) fn command(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Option<Result<PlayerCommand, ContractError>> {
    let command = match (function, args) {
        ("sidebar", [Value::Bytes(title), Value::Bytes(lines)]) => {
            sidebar(worlds, title, lines, None)
        }
        (
            "scored-sidebar",
            [
                Value::Bytes(title),
                Value::Bytes(lines),
                Value::Bytes(scores),
            ],
        ) => sidebar(worlds, title, lines, Some(scores)),
        ("clear-sidebar", []) => Ok(BoardCommand::ClearSidebar),
        (
            "team",
            [
                Value::Str(name),
                Value::Bytes(prefix),
                Value::Bytes(suffix),
                Value::Str(color),
                Value::Str(members),
            ],
        ) => team(
            worlds,
            by,
            name,
            [prefix, suffix],
            color,
            members,
            TeamRules::default(),
        ),
        (
            "ruled-team",
            [
                Value::Str(name),
                Value::Bytes(prefix),
                Value::Bytes(suffix),
                Value::Str(color),
                Value::Str(members),
                Value::Str(name_tags),
                Value::Str(collision),
                Value::Bool(see_invisible),
            ],
        ) => rules(name_tags, collision, *see_invisible)
            .and_then(|r| team(worlds, by, name, [prefix, suffix], color, members, r)),
        ("remove-team", [Value::Str(name)]) => team_name(by, name).map(BoardCommand::RemoveTeam),
        ("below-name", [Value::Bytes(title), Value::Str(list)]) => {
            text(worlds, title).and_then(|title| scores(ScoreSlot::BelowName, title, list))
        }
        ("list-scores", [Value::Str(list)]) => scores(ScoreSlot::List, Text::default(), list),
        ("clear-below-name", []) => Ok(BoardCommand::ClearScores(ScoreSlot::BelowName)),
        ("clear-list-scores", []) => Ok(BoardCommand::ClearScores(ScoreSlot::List)),
        _ => return None,
    };
    Some(command.map(|c| PlayerCommand::Board(Box::new(c))))
}

fn sidebar(
    worlds: &Worlds,
    title: &[u8],
    lines: &[u8],
    scores: Option<&[u8]>,
) -> Result<BoardCommand, ContractError> {
    let lines = texts(worlds, lines, usize::MAX)?;
    if lines.len() > SIDEBAR_LINES {
        return Err(failed(format!(
            "the sidebar shows at most {SIDEBAR_LINES} lines, not {}",
            lines.len()
        )));
    }
    let scores = match scores {
        None => vec![None; lines.len()],
        Some(bytes) => texts(worlds, bytes, usize::MAX)?
            .into_iter()
            .map(|t| Some(t).filter(|t| !t.to_plain().is_empty()))
            .collect(),
    };
    if scores.len() != lines.len() {
        return Err(failed("the sidebar takes one score text for each line"));
    }
    Ok(BoardCommand::Sidebar {
        title: text(worlds, title)?,
        lines: lines.into_iter().zip(scores).collect(),
    })
}

/// The client's name of a plugin's team: the plugin's hash, then the name,
/// so two plugins never share a team.
fn team_name(by: &Sender<'_>, team: &str) -> Result<String, ContractError> {
    if team.is_empty() || team.len() > 32 {
        return Err(failed("a team name has 1 to 32 bytes"));
    }
    #[allow(clippy::cast_possible_truncation, reason = "a short tag is enough")]
    let tag = crate::model::hash_bytes(by.plugin.as_bytes()) as u32;
    Ok(format!("{tag:08x}_{team}"))
}

fn who(value: &str) -> Result<Who, ContractError> {
    Ok(match value {
        "always" => Who::Everyone,
        "never" => Who::Nobody,
        "own-team" => Who::OwnTeam,
        "other-teams" => Who::OtherTeams,
        other => return Err(failed(format!("no team rule `{other}`"))),
    })
}

fn rules(
    name_tags: &str,
    collision: &str,
    see_invisible: bool,
) -> Result<TeamRules, ContractError> {
    Ok(TeamRules {
        name_tags: who(name_tags)?,
        collision: who(collision)?,
        see_invisible,
    })
}

fn team(
    worlds: &Worlds,
    by: &Sender<'_>,
    team: &str,
    [prefix, suffix]: [&[u8]; 2],
    color: &str,
    members: &str,
    rules: TeamRules,
) -> Result<BoardCommand, ContractError> {
    if !color.is_empty() && !TEAM_COLORS.contains(&color) {
        return Err(failed(format!("no team colour `{color}`")));
    }
    Ok(BoardCommand::Team {
        name: team_name(by, team)?,
        prefix: text(worlds, prefix)?,
        suffix: text(worlds, suffix)?,
        color: color.to_owned(),
        members: members
            .lines()
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .collect(),
        rules,
    })
}

fn scores(slot: ScoreSlot, title: Text, list: &str) -> Result<BoardCommand, ContractError> {
    let mut scores = Vec::new();
    for line in list.lines() {
        if scores.len() == SCORES {
            return Err(failed(format!("a call gives at most {SCORES} numbers")));
        }
        let (name, score) = line
            .split_once(' ')
            .filter(|(name, _)| !name.is_empty())
            .and_then(|(name, score)| Some((name, score.parse().ok()?)))
            .ok_or_else(|| failed(format!("`{line}` is not a name, a space and a number")))?;
        scores.push((name.to_owned(), score));
    }
    Ok(BoardCommand::Scores {
        slot,
        title,
        scores,
    })
}
