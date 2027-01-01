//! What `host:display` puts on a client's scoreboard: the sidebar, teams and
//! the numbers under names and in the tab list.

use crate::model::Text;

/// One change to the scoreboard that a player's client shows.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BoardCommand {
    /// Shows the sidebar, or changes it: a title and at most 15 lines, top first.
    Sidebar {
        /// The line above the others.
        title: Text,
        /// The lines, top first, each with the text shown in place of its score.
        lines: Vec<(Text, Option<Text>)>,
    },
    /// Takes the sidebar away.
    ClearSidebar,
    /// Adds a team on the client, or changes it.
    Team {
        /// The team's name on the client; the host derives it from the plugin and its team name.
        name: String,
        /// Text before each member's name.
        prefix: Text,
        /// Text after each member's name.
        suffix: Text,
        /// A colour name such as `red` or `dark_blue`, or empty for none.
        color: String,
        /// The members' names.
        members: Vec<String>,
        /// What the members see of and do to others.
        rules: TeamRules,
    },
    /// Removes a team from the client.
    RemoveTeam(String),
    /// Shows numbers in one place, in place of those shown there before.
    Scores {
        /// Where.
        slot: ScoreSlot,
        /// Follows the number under a name; empty in the tab list.
        title: Text,
        /// Player names and their numbers.
        scores: Vec<(String, i32)>,
    },
    /// Takes the numbers of one place away.
    ClearScores(ScoreSlot),
    /// The client gets `nickname` in place of the account name of another player, in teams
    /// and beside numbers; `None` gives the account name back.
    Alias {
        /// The account name.
        account: String,
        /// The name in its place.
        nickname: Option<String>,
    },
    /// A change of the scoreboard of the instance, which every client shows.
    Shared(Vec<crate::model::scoreboard::ScoreboardUpdate>),
}

/// Where a client shows numbers beside player names.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum ScoreSlot {
    /// Beside the names in the tab list.
    List,
    /// Under the name tags.
    BelowName,
}

/// The rules of a team.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TeamRules {
    /// Who sees the members' name tags.
    pub name_tags: Who,
    /// Whom the members push and are pushed by.
    pub collision: Who,
    /// Whether members see each other when invisible.
    pub see_invisible: bool,
}

/// Which players a team rule covers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Who {
    /// Every player.
    #[default]
    Everyone,
    /// No player.
    Nobody,
    /// The team's members.
    OwnTeam,
    /// Players who are not in the team.
    OtherTeams,
}

impl Who {
    /// The rule that a plugin names `always`, `never`, `own-team` or `other-teams`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "always" => Self::Everyone,
            "never" => Self::Nobody,
            "own-team" => Self::OwnTeam,
            "other-teams" => Self::OtherTeams,
            _ => return None,
        })
    }

    /// The name that [`Who::parse`] reads.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Everyone => "always",
            Self::Nobody => "never",
            Self::OwnTeam => "own-team",
            Self::OtherTeams => "other-teams",
        }
    }
}
