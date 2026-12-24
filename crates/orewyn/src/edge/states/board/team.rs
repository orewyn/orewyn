//! The teams.

use std::collections::BTreeSet;

use crate::model::Text;
use crate::model::board::{TeamRules, Who};
use crate::protocol::generated::play::clientbound::SetPlayerTeam;
use crate::protocol::generated::types::{
    CollisionRule, NameTagVisibility, TeamChange, TeamColor, TeamParameters,
};
use crate::protocol::{BoundedString, PrefixedVec, marker};

use super::{Board, name};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

fn players(members: &[String]) -> Result<PrefixedVec<BoundedString<32_767>, 1_048_576>, EdgeError> {
    PrefixedVec::new(members.iter().map(|m| name(m)).collect())
        .map_err(|_| EdgeError::Setup("too many team members".into()))
}

/// The settings of a team as the client takes them.
pub(super) fn parameters(
    team: &str,
    [prefix, suffix]: [&Text; 2],
    color: &str,
    rules: TeamRules,
) -> Result<TeamParameters, EdgeError> {
    Ok(TeamParameters {
        display_name: component(&Text::plain(team))?,
        prefix: component(prefix)?,
        suffix: component(suffix)?,
        // Vanilla names whom a tag hides from, a rule names who sees it.
        name_tag_visibility: match rules.name_tags {
            Who::Everyone => NameTagVisibility::Always,
            Who::Nobody => NameTagVisibility::Never,
            Who::OwnTeam => NameTagVisibility::HideForOtherTeams,
            Who::OtherTeams => NameTagVisibility::HideForOwnTeam,
        },
        collision_rule: match rules.collision {
            Who::Everyone => CollisionRule::Always,
            Who::Nobody => CollisionRule::Never,
            Who::OwnTeam => CollisionRule::PushOwnTeam,
            Who::OtherTeams => CollisionRule::PushOtherTeams,
        },
        color: team_color(color),
        options: if rules.see_invisible { 2 } else { 0 },
    })
}

impl Board {
    /// Adds a team or changes it; members who left or joined are sent as such.
    pub(super) async fn team(
        &mut self,
        io: &mut Io<marker::Play>,
        team: &str,
        parameters: TeamParameters,
        members: &[String],
    ) -> Result<(), EdgeError> {
        // A vanilla client that is told twice that a name left disconnects.
        let mut seen = BTreeSet::new();
        let mut members = members.to_vec();
        members.retain(|m| seen.insert(m.clone()));
        // The client keeps a name on one team and moves it to the newest, and
        // disconnects when told that it left a team it is not on.
        for (other, names) in &mut self.teams {
            if other != team {
                names.retain(|m| !seen.contains(m));
            }
        }
        let changes = match self.teams.insert(team.to_owned(), members.clone()) {
            None => vec![TeamChange::Add {
                parameters,
                players: players(&members)?,
            }],
            Some(old) => {
                let left: Vec<_> = old
                    .iter()
                    .filter(|m| !members.contains(m))
                    .cloned()
                    .collect();
                let joined: Vec<_> = members
                    .iter()
                    .filter(|m| !old.contains(m))
                    .cloned()
                    .collect();
                let mut changes = vec![TeamChange::Change { parameters }];
                if !left.is_empty() {
                    changes.push(TeamChange::Leave {
                        players: players(&left)?,
                    });
                }
                if !joined.is_empty() {
                    changes.push(TeamChange::Join {
                        players: players(&joined)?,
                    });
                }
                changes
            }
        };
        for change in changes {
            io.send(&SetPlayerTeam {
                name: name(team),
                change,
            })
            .await?;
        }
        Ok(())
    }

    /// Removes a team, if the client knows it.
    pub(super) async fn remove_team(
        &mut self,
        io: &mut Io<marker::Play>,
        team: &str,
    ) -> Result<(), EdgeError> {
        if self.teams.remove(team).is_none() {
            return Ok(());
        }
        io.send(&SetPlayerTeam {
            name: name(team),
            change: TeamChange::Remove,
        })
        .await
    }
}

/// The colour names of `host:display`, in vanilla's order.
pub(crate) const TEAM_COLORS: [&str; 16] = [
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

fn team_color(color: &str) -> Option<TeamColor> {
    use TeamColor as C;
    let all = [
        C::Black,
        C::DarkBlue,
        C::DarkGreen,
        C::DarkAqua,
        C::DarkRed,
        C::DarkPurple,
        C::Gold,
        C::Gray,
        C::DarkGray,
        C::Blue,
        C::Green,
        C::Aqua,
        C::Red,
        C::LightPurple,
        C::Yellow,
        C::White,
    ];
    TEAM_COLORS
        .into_iter()
        .zip(all)
        .find_map(|(name, c)| (name == color).then_some(c))
}
