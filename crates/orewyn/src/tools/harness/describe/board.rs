//! What the sidebar, the teams and the numbers beside names show.

use crate::tools::testclient::Seen;

pub(super) fn describe(seen: Seen) -> (&'static str, String) {
    match seen {
        Seen::Sidebar(t) => ("sidebar", t),
        Seen::SidebarLine(t, score) => ("sidebar-line", format!("{score} {t}")),
        Seen::SidebarScoredLine(t, score, text) => {
            ("sidebar-line", format!("{score} {t} = {text}"))
        }
        Seen::SidebarLineRemoved => ("sidebar-line-removed", String::new()),
        Seen::SidebarRemoved => ("sidebar-removed", String::new()),
        Seen::BelowName(title) => ("below-name", title),
        Seen::BelowNameRemoved => ("below-name-removed", String::new()),
        Seen::ListScores => ("list-scores", String::new()),
        Seen::ListScoresRemoved => ("list-scores-removed", String::new()),
        Seen::Score(place, name, score) => ("score", format!("{place} {name} {score}")),
        Seen::ScoreRemoved(place, name) => ("score-removed", format!("{place} {name}")),
        Seen::Objective(name, title) => ("objective", format!("{name} {title}")),
        Seen::ObjectiveRemoved(name) => ("objective-removed", name),
        Seen::Display(slot, name) => ("display", format!("{slot} {name}")),
        Seen::ObjectiveScore(objective, holder, score) => {
            ("objective-score", format!("{objective} {holder} {score}"))
        }
        Seen::ObjectiveScoreRemoved(objective, holder) => (
            "objective-score-removed",
            format!("{objective} {holder}"),
        ),
        Seen::Team {
            prefix,
            suffix,
            color,
            members,
            rules,
            ..
        } => {
            let rules = rules.map_or_else(String::new, |(tags, collision, invisible)| {
                format!(" name-tags={tags} collision={collision} see-invisible={invisible}")
            });
            let color = color.unwrap_or_default();
            let members = members.join(",");
            (
                "team",
                format!("{prefix}|{suffix} {color} {members}{rules}"),
            )
        }
        Seen::TeamJoined(_, names) => ("team-joined", names.join(",")),
        Seen::TeamLeft(_, names) => ("team-left", names.join(",")),
        Seen::TeamRemoved(_) => ("team-removed", String::new()),
        other => ("sidebar", format!("{other:?}")),
    }
}
