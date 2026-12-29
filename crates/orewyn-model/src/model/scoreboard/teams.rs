//! The teams of the instance, which selectors, friendly fire and every client share
//! ([ADR-0742](../../../../docs/adr/ADR-0742-the-instance-keeps-the-teams.md)).

use std::collections::BTreeMap;

use crate::model::Text;
use crate::model::board::{TeamRules, Who};

/// The most teams.
pub const MAX_TEAMS: usize = 256;
/// The most names that are in a team, over all teams.
pub const MAX_TEAM_MEMBERS: usize = 65_536;
/// The most members that one update of a join snapshot holds.
const JOINED_AT_ONCE: usize = 1_024;
/// The most bytes of a team's name.
const MAX_TEAM_NAME: usize = 128;

/// What a team looks like and what its members can do.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Team {
    /// The name that players see.
    pub title: Text,
    /// Text before each member's name.
    pub prefix: Text,
    /// Text after each member's name.
    pub suffix: Text,
    /// A colour name such as `red` or `dark_blue`, or empty for none.
    pub color: String,
    /// Whether members can hurt each other.
    pub friendly_fire: bool,
    /// What the members see of and do to others.
    pub rules: TeamRules,
    /// Who reads that a member died. No client is sent it.
    pub death_messages: Who,
}

/// One change of the teams.
#[derive(Debug, Clone, PartialEq)]
pub enum TeamChange {
    /// Adds a team, or changes it and keeps its members and its `death_messages`: a new
    /// team takes those of the change.
    Set(String, Box<Team>),
    /// Sets who reads that a member of a team died.
    DeathMessages(String, Who),
    /// Removes a team.
    Remove(String),
    /// Puts a holder in a team, and takes it out of its old one.
    Join {
        /// The team.
        team: String,
        /// A player's name or an entity's UUID.
        holder: String,
    },
    /// Takes a holder out of its team.
    Leave(String),
}

/// What a client must be told after a change.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TeamUpdate {
    /// A new or changed team.
    Set(String, Box<Team>),
    /// A team that is gone.
    Remove(String),
    /// Holders that joined a team.
    Join(String, Vec<String>),
    /// A holder that left a team.
    Leave(String, String),
}

/// The teams. A holder is in one team at most.
#[derive(Debug, Clone, Default)]
pub struct Teams {
    teams: BTreeMap<String, Team>,
    /// The team of each holder.
    members: BTreeMap<String, String>,
}

impl Teams {
    /// The teams, by name.
    pub fn all(&self) -> impl Iterator<Item = (&String, &Team)> {
        self.teams.iter()
    }

    /// The team of a holder.
    #[must_use]
    pub fn of(&self, holder: &str) -> Option<&str> {
        self.members.get(holder).map(String::as_str)
    }

    /// The holders in a team, sorted.
    pub fn members<'a>(&'a self, team: &'a str) -> impl Iterator<Item = &'a String> {
        let found = self.members.iter().filter(move |(_, t)| *t == team);
        found.map(|(holder, _)| holder)
    }

    /// Each holder that is in a team, sorted, with its team.
    pub fn memberships(&self) -> impl Iterator<Item = (&str, &str)> {
        let all = self.members.iter();
        all.map(|(holder, team)| (holder.as_str(), team.as_str()))
    }

    /// Whether both are in one team that has no friendly fire.
    #[must_use]
    pub fn spares(&self, attacker: &str, target: &str) -> bool {
        self.of(attacker).is_some_and(|team| {
            self.of(target) == Some(team) && self.teams.get(team).is_some_and(|t| !t.friendly_fire)
        })
    }

    /// Whether `other` reads that the player `dead` died, as vanilla: a team that keeps it to
    /// itself does not tell `dead` either, which has its death screen.
    #[must_use]
    pub fn tells_death(&self, dead: &str, other: &str) -> bool {
        let Some(name) = self.of(dead) else {
            return true;
        };
        let who = self
            .teams
            .get(name)
            .map_or_else(Who::default, |t| t.death_messages);
        match who {
            Who::Everyone => true,
            Who::Nobody => false,
            Who::OwnTeam => other != dead && self.of(other) == Some(name),
            Who::OtherTeams => self.of(other) != Some(name),
        }
    }

    /// Applies one change and says what the clients must be told.
    ///
    /// # Errors
    ///
    /// The team is not there or a limit is reached. The teams are then as they were.
    pub(super) fn apply(&mut self, change: TeamChange) -> Result<Vec<TeamUpdate>, String> {
        Ok(match change {
            TeamChange::Set(name, mut team) => {
                if !self.teams.contains_key(&name) && self.teams.len() >= MAX_TEAMS {
                    return Err(format!("at most {MAX_TEAMS} teams"));
                }
                if let Some(old) = self.teams.get(&name) {
                    team.death_messages = old.death_messages;
                }
                self.teams.insert(name.clone(), (*team).clone());
                vec![TeamUpdate::Set(name, team)]
            }
            TeamChange::DeathMessages(name, who) => {
                let team = self.teams.get_mut(&name);
                team.ok_or_else(|| format!("no team `{name}`"))?
                    .death_messages = who;
                Vec::new()
            }
            TeamChange::Remove(name) => {
                if self.teams.remove(&name).is_none() {
                    return Err(format!("no team `{name}`"));
                }
                self.members.retain(|_, t| *t != name);
                vec![TeamUpdate::Remove(name)]
            }
            TeamChange::Join { team, holder } => self.join(team, holder)?,
            TeamChange::Leave(holder) => {
                let old = self.members.remove(&holder);
                old.map(|team| TeamUpdate::Leave(team, holder))
                    .into_iter()
                    .collect()
            }
        })
    }

    fn join(&mut self, team: String, holder: String) -> Result<Vec<TeamUpdate>, String> {
        if !self.teams.contains_key(&team) {
            return Err(format!("no team `{team}`"));
        }
        let old = self.members.get(&holder);
        if old == Some(&team) {
            return Ok(Vec::new());
        }
        if old.is_none() && self.members.len() >= MAX_TEAM_MEMBERS {
            return Err(format!("at most {MAX_TEAM_MEMBERS} team members"));
        }
        let old = self.members.insert(holder.clone(), team.clone());
        let left = old.map(|old| TeamUpdate::Leave(old, holder.clone()));
        let joined = TeamUpdate::Join(team, vec![holder]);
        Ok(left.into_iter().chain([joined]).collect())
    }

    /// What a client that just joined must be told.
    pub(super) fn snapshot(&self) -> Vec<TeamUpdate> {
        let mut updates = Vec::new();
        for (name, team) in &self.teams {
            updates.push(TeamUpdate::Set(name.clone(), Box::new(team.clone())));
            let members: Vec<String> = self.members(name).cloned().collect();
            // In parts: a client refuses a packet of every member of a large team.
            let parts = members.chunks(JOINED_AT_ONCE);
            updates.extend(parts.map(|p| TeamUpdate::Join(name.clone(), p.to_vec())));
        }
        updates
    }
}

/// Checks the name of a team: one word of at most 128 bytes.
///
/// # Errors
///
/// What is wrong with it.
pub fn team_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > MAX_TEAM_NAME || name.contains(char::is_whitespace) {
        return Err(format!(
            "a team name is one word of at most {MAX_TEAM_NAME} bytes, not `{name}`"
        ));
    }
    Ok(())
}
