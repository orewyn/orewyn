//! The sidebar and the teams of `host:display`
//! ([ADR 0118](../../../../docs/adr/0118-host-display.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::model::Text;
use crate::protocol::generated::play::clientbound::{
    ResetScore, SetDisplayObjective, SetObjective, SetPlayerTeam, SetScore,
};
use crate::protocol::generated::types::{
    CollisionRule, NameTagVisibility, NumberFormat, ObjectiveChange, ObjectiveDisplay,
    ObjectiveRenderType, TeamChange, TeamColor, TeamParameters,
};
use crate::protocol::{BoundedString, PrefixedVec, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

/// The objective that holds the sidebar's lines.
const OBJECTIVE: &str = "orewyn_sidebar";
/// The display slot of the sidebar.
const SIDEBAR: i32 = 1;

/// The sidebar and the teams the client shows.
#[derive(Debug, Default)]
pub(crate) struct Board {
    /// The sidebar's line count, if the client shows it.
    sidebar: Option<usize>,
    /// The teams the client knows, with their members: each name on one team.
    teams: BTreeMap<String, Vec<String>>,
}

fn name<const N: usize>(s: &str) -> BoundedString<N> {
    BoundedString::truncated(s)
}

/// The score holder of line `i`; the line's text hides it.
fn owner(i: usize) -> BoundedString<32_767> {
    name(&format!("orewyn_line_{i:02}"))
}

fn players(members: &[String]) -> Result<PrefixedVec<BoundedString<32_767>, 1_048_576>, EdgeError> {
    PrefixedVec::new(members.iter().map(|m| name(m)).collect())
        .map_err(|_| EdgeError::Setup("too many team members".into()))
}

impl Board {
    /// Shows the sidebar or changes it; lines that are gone are reset.
    pub(crate) async fn sidebar(
        &mut self,
        io: &mut Io<marker::Play>,
        title: &Text,
        lines: &[Text],
    ) -> Result<(), EdgeError> {
        let display = ObjectiveDisplay {
            display_name: component(title)?,
            render_type: ObjectiveRenderType::Integer,
            number_format: Some(NumberFormat::Blank),
        };
        let old = self.sidebar.replace(lines.len());
        let change = if old.is_some() {
            ObjectiveChange::Change { display }
        } else {
            ObjectiveChange::Add { display }
        };
        io.send(&SetObjective {
            name: name(OBJECTIVE),
            change,
        })
        .await?;
        if old.is_none() {
            io.send(&SetDisplayObjective {
                slot: VarInt(SIDEBAR),
                objective_name: name(OBJECTIVE),
            })
            .await?;
        }
        // The sidebar sorts by score, highest first.
        for ((i, line), score) in lines.iter().enumerate().zip((1..=lines.len()).rev()) {
            io.send(&SetScore {
                owner: owner(i),
                objective: name(OBJECTIVE),
                score: VarInt(i32::try_from(score).unwrap_or(i32::MAX)),
                display: Some(component(line)?),
                number_format: None,
            })
            .await?;
        }
        for i in lines.len()..old.unwrap_or(0) {
            io.send(&ResetScore {
                owner: owner(i),
                objective_name: Some(name(OBJECTIVE)),
            })
            .await?;
        }
        Ok(())
    }

    /// Takes the sidebar away, if the client shows it.
    pub(crate) async fn clear_sidebar(
        &mut self,
        io: &mut Io<marker::Play>,
    ) -> Result<(), EdgeError> {
        if self.sidebar.take().is_none() {
            return Ok(());
        }
        io.send(&SetObjective {
            name: name(OBJECTIVE),
            change: ObjectiveChange::Remove,
        })
        .await
    }

    /// Adds a team or changes it; members who left or joined are sent as such.
    pub(crate) async fn team(
        &mut self,
        io: &mut Io<marker::Play>,
        team: &str,
        [prefix, suffix]: [&Text; 2],
        color: &str,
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
        let parameters = TeamParameters {
            display_name: component(&Text::plain(team))?,
            prefix: component(prefix)?,
            suffix: component(suffix)?,
            name_tag_visibility: NameTagVisibility::Always,
            collision_rule: CollisionRule::Always,
            color: team_color(color),
            options: 0,
        };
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
    pub(crate) async fn remove_team(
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
pub(super) const TEAM_COLORS: [&str; 16] = [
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
