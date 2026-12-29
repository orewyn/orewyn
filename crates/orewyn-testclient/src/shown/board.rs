//! What a scoreboard packet shows: the sidebar, teams and the numbers beside names.

use crate::protocol::BoundedString;
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::clientbound::{SetPlayerTeam, SetScore};
use crate::protocol::generated::types::{
    CollisionRule, NameTagVisibility, NumberFormat, ObjectiveChange, TeamChange, TeamParameters,
};

use crate::tools::testclient::markup::markup;
use crate::tools::testclient::seen::Seen;
use crate::tools::testclient::seen_scoreboard::SeenScoreboard;

/// The place of a score objective; `None` for the sidebar.
fn place(objective: &str) -> Option<&'static str> {
    match objective {
        "orewyn_list" => Some("list"),
        "orewyn_below" => Some("below-name"),
        _ => None,
    }
}

/// What a packet shows of an objective of the scoreboard of the instance. The ones that a
/// plugin shows one player have names that start `orewyn_`.
fn shared(packet: &Clientbound) -> Option<SeenScoreboard> {
    let own = |name: &str| name.starts_with("orewyn_");
    Some(match packet {
        Clientbound::SetObjective(o) if !own(o.name.as_str()) => {
            let name = o.name.as_str().to_owned();
            match &o.change {
                ObjectiveChange::Add { display } | ObjectiveChange::Change { display } => {
                    let title = markup(&display.display_name);
                    match &display.number_format {
                        None => SeenScoreboard::Objective(name, title),
                        Some(f) => SeenScoreboard::FormattedObjective(name, title, format(f)),
                    }
                }
                ObjectiveChange::Remove => SeenScoreboard::ObjectiveRemoved(name),
            }
        }
        Clientbound::SetDisplayObjective(d) if !own(d.objective_name.as_str()) => {
            SeenScoreboard::Display(d.slot.0, d.objective_name.as_str().to_owned())
        }
        Clientbound::SetScore(s) if !own(s.objective.as_str()) => shared_score(s),
        Clientbound::ResetScore(r) => {
            let objective = r.objective_name.as_ref()?.as_str();
            (!own(objective)).then(|| {
                let holder = r.owner.as_str().to_owned();
                SeenScoreboard::ScoreRemoved(objective.to_owned(), holder)
            })?
        }
        _ => return None,
    })
}

fn format(number_format: &NumberFormat) -> String {
    match number_format {
        NumberFormat::Blank => "blank".to_owned(),
        NumberFormat::Styled { .. } => "styled".to_owned(),
        NumberFormat::Fixed { value } => format!("fixed {}", markup(value)),
    }
}

fn shared_score(s: &SetScore) -> SeenScoreboard {
    let objective = s.objective.as_str().to_owned();
    let holder = s.owner.as_str().to_owned();
    if s.display.is_none() && s.number_format.is_none() {
        return SeenScoreboard::Score(objective, holder, s.score.0);
    }
    let name = s.display.as_ref().map(markup).unwrap_or_default();
    let shown = s.number_format.as_ref().map(format).unwrap_or_default();
    SeenScoreboard::LookedScore(objective, holder, s.score.0, name, shown)
}

pub(super) fn shown(packet: &Clientbound) -> Option<Seen> {
    if let Some(seen) = shared(packet) {
        return Some(Seen::Scoreboard(seen));
    }
    Some(match packet {
        Clientbound::SetObjective(o) => {
            let title = match &o.change {
                ObjectiveChange::Add { display } | ObjectiveChange::Change { display } => {
                    Some(markup(&display.display_name))
                }
                ObjectiveChange::Remove => None,
            };
            match (place(o.name.as_str()), title) {
                (Some("list"), Some(_)) => Seen::ListScores,
                (Some("list"), None) => Seen::ListScoresRemoved,
                (Some(_), Some(title)) => Seen::BelowName(title),
                (Some(_), None) => Seen::BelowNameRemoved,
                (None, Some(title)) => Seen::Sidebar(title),
                (None, None) => Seen::SidebarRemoved,
            }
        }
        Clientbound::SetScore(s) => score(s),
        Clientbound::ResetScore(r) => {
            let objective = r.objective_name.as_ref().map(BoundedString::as_str);
            match objective.and_then(place) {
                Some(place) => Seen::ScoreRemoved(place, r.owner.as_str().to_owned()),
                None => Seen::SidebarLineRemoved,
            }
        }
        Clientbound::SetPlayerTeam(t) => team(t),
        _ => return None,
    })
}

fn score(s: &SetScore) -> Seen {
    if let Some(place) = place(s.objective.as_str()) {
        return Seen::Score(place, s.owner.as_str().to_owned(), s.score.0);
    }
    let line = s.display.as_ref().map(markup).unwrap_or_default();
    match &s.number_format {
        Some(NumberFormat::Fixed { value }) => {
            Seen::SidebarScoredLine(line, s.score.0, markup(value))
        }
        _ => Seen::SidebarLine(line, s.score.0),
    }
}

fn rules(p: &TeamParameters) -> Option<(String, String, bool)> {
    let unset = p.name_tag_visibility == NameTagVisibility::Always
        && p.collision_rule == CollisionRule::Always
        && p.options & 2 == 0;
    (!unset).then(|| {
        (
            format!("{:?}", p.name_tag_visibility),
            format!("{:?}", p.collision_rule),
            p.options & 2 != 0,
        )
    })
}

fn added(name: String, parameters: &TeamParameters, members: Vec<String>) -> Seen {
    Seen::Team {
        name,
        prefix: markup(&parameters.prefix),
        suffix: markup(&parameters.suffix),
        color: parameters.color.as_ref().map(|c| format!("{c:?}")),
        members,
        rules: rules(parameters),
    }
}

fn team(t: &SetPlayerTeam) -> Seen {
    let name = t.name.as_str().to_owned();
    let names = |p: &[_]| {
        p.iter()
            .map(|n: &BoundedString<32_767>| n.as_str().to_owned())
            .collect()
    };
    match &t.change {
        TeamChange::Add {
            parameters,
            players,
        } => added(name, parameters, names(players)),
        TeamChange::Change { parameters } => added(name, parameters, Vec::new()),
        TeamChange::Join { players } => Seen::TeamJoined(name, names(players)),
        TeamChange::Leave { players } => Seen::TeamLeft(name, names(players)),
        TeamChange::Remove => Seen::TeamRemoved(name),
    }
}
