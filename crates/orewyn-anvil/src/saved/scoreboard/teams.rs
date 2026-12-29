//! The `Teams` list of `scoreboard.dat`, as vanilla writes it.

use std::collections::BTreeMap;

use crate::model::Text;
use crate::model::board::{TeamRules, Who};
use crate::model::scoreboard::{self, ScoreChange, Team, TeamChange, Teams};
use crate::model::team_color_index;
use crate::wire::{Nbt, NbtCompound, NbtList};

use super::{component, compounds, text, title, to_nbt};
use crate::saved::byte;

/// Vanilla's names of who sees name tags and death messages. A name says whom they are
/// hidden from.
const VISIBILITIES: [(&str, Who); 4] = [
    ("always", Who::Everyone),
    ("never", Who::Nobody),
    ("hideForOtherTeams", Who::OwnTeam),
    ("hideForOwnTeam", Who::OtherTeams),
];
/// Vanilla's names of the collision rules.
const COLLISIONS: [(&str, Who); 4] = [
    ("always", Who::Everyone),
    ("never", Who::Nobody),
    ("pushOwnTeam", Who::OwnTeam),
    ("pushOtherTeams", Who::OtherTeams),
];

fn rule(saved: &NbtCompound, key: &str, names: &[(&str, Who)]) -> Who {
    let name = text(saved, key);
    let found = names.iter().find(|(n, _)| Some(*n) == name);
    found.map_or_else(Who::default, |&(_, who)| who)
}

fn rule_name(who: Who, names: &[(&str, Who)]) -> Nbt {
    let found = names.iter().find(|(_, w)| *w == who);
    Nbt::String(found.map_or("always", |(name, _)| name).to_owned())
}

/// A flag that vanilla takes as set where the file does not say.
fn flag(saved: &NbtCompound, key: &str) -> bool {
    !matches!(saved.get(key), Some(Nbt::Byte(0)))
}

fn read(saved: &NbtCompound, name: &str) -> Team {
    let color = text(saved, "TeamColor").filter(|c| team_color_index(c).is_some());
    Team {
        title: title(saved, name),
        prefix: component(saved, "MemberNamePrefix").unwrap_or_default(),
        suffix: component(saved, "MemberNameSuffix").unwrap_or_default(),
        color: color.unwrap_or_default().to_owned(),
        friendly_fire: flag(saved, "AllowFriendlyFire"),
        rules: TeamRules {
            name_tags: rule(saved, "NameTagVisibility", &VISIBILITIES),
            collision: rule(saved, "CollisionRule", &COLLISIONS),
            see_invisible: flag(saved, "SeeFriendlyInvisibles"),
        },
        death_messages: rule(saved, "DeathMessageVisibility", &VISIBILITIES),
    }
}

fn players(saved: &NbtCompound) -> impl Iterator<Item = &str> {
    let list = match saved.get("Players") {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    };
    list.iter().filter_map(Nbt::as_str)
}

/// The changes that build the teams of `data`.
///
/// # Errors
///
/// A name that the teams do not take.
pub(super) fn changes(data: &NbtCompound) -> Result<Vec<ScoreChange>, String> {
    let mut changes = Vec::new();
    for saved in compounds(data, "Teams") {
        let Some(name) = text(saved, "Name") else {
            continue;
        };
        scoreboard::team_name(name)?;
        let team = Box::new(read(saved, name));
        let death_messages = team.death_messages;
        changes.push(ScoreChange::Team(TeamChange::Set(name.to_owned(), team)));
        // A name that the file holds twice keeps the last of it, as for the rest of a team.
        let change = TeamChange::DeathMessages(name.to_owned(), death_messages);
        changes.push(ScoreChange::Team(change));
        for holder in players(saved) {
            scoreboard::holder_name(holder)?;
            let (team, holder) = (name.to_owned(), holder.to_owned());
            changes.push(ScoreChange::Team(TeamChange::Join { team, holder }));
        }
    }
    Ok(changes)
}

/// A team over what the file held of it. Only what differs is written, so that a component
/// which says more than Orewyn reads stays.
fn over(name: &str, now: &Team, mut saved: NbtCompound) -> NbtCompound {
    let held = read(&saved, name);
    saved.insert("Name", Nbt::String(name.to_owned()));
    let texts: [(&str, &Text, &Text); 3] = [
        ("DisplayName", &held.title, &now.title),
        ("MemberNamePrefix", &held.prefix, &now.prefix),
        ("MemberNameSuffix", &held.suffix, &now.suffix),
    ];
    for (key, then, text) in texts {
        if then != text {
            saved.insert(key, to_nbt(text));
        }
    }
    if held.color != now.color {
        if now.color.is_empty() {
            saved.remove("TeamColor");
        } else {
            saved.insert("TeamColor", Nbt::String(now.color.clone()));
        }
    }
    if held.friendly_fire != now.friendly_fire {
        saved.insert("AllowFriendlyFire", byte(now.friendly_fire));
    }
    if held.rules.see_invisible != now.rules.see_invisible {
        saved.insert("SeeFriendlyInvisibles", byte(now.rules.see_invisible));
    }
    if held.rules.name_tags != now.rules.name_tags {
        let name = rule_name(now.rules.name_tags, &VISIBILITIES);
        saved.insert("NameTagVisibility", name);
    }
    if held.rules.collision != now.rules.collision {
        let name = rule_name(now.rules.collision, &COLLISIONS);
        saved.insert("CollisionRule", name);
    }
    if held.death_messages != now.death_messages {
        let name = rule_name(now.death_messages, &VISIBILITIES);
        saved.insert("DeathMessageVisibility", name);
    }
    saved
}

/// The list to write: the teams of now over what `data` held of them.
pub(super) fn saved(teams: &Teams, data: &NbtCompound) -> Vec<NbtCompound> {
    let mut held: BTreeMap<&str, &NbtCompound> = compounds(data, "Teams")
        .filter_map(|c| Some((text(c, "Name")?, c)))
        .collect();
    let mut members: BTreeMap<&str, Vec<Nbt>> = BTreeMap::new();
    for (holder, team) in teams.memberships() {
        let players = members.entry(team).or_default();
        players.push(Nbt::String(holder.to_owned()));
    }
    let mut out = Vec::new();
    for (name, now) in teams.all() {
        let was = held.remove(name.as_str()).cloned().unwrap_or_default();
        let mut team = over(name, now, was);
        let players = members.remove(name.as_str()).unwrap_or_default();
        // Strings alone, so the list is never mixed.
        if let Ok(players) = NbtList::new(players) {
            team.insert("Players", Nbt::List(players));
        }
        out.push(team);
    }
    out
}
