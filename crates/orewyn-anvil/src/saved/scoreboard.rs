//! `scoreboard.dat`: the objectives, scores, display slots and teams. What orewyn does not
//! use of an objective, a score or a team stays as it is
//! ([ADR-0740](../../../../docs/adr/ADR-0740-the-scoreboard-is-saved-in-vanilla-s-file.md),
//! [ADR-0747](../../../../docs/adr/ADR-0747-the-teams-are-saved-with-the-scoreboard.md)).

mod teams;

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::model::Text;
use crate::model::scoreboard::{Objective, ScoreChange, Scoreboard, ScoreboardStore, Slot};
use crate::wire::{Nbt, NbtCompound, NbtList};

use super::{byte, invalid, read_data, write_data};
use crate::error::AnvilError;
use crate::world::WorldFolder;

const FILE: &str = "scoreboard.dat";
const TRIGGER: &str = "trigger";

/// The scoreboard of a save.
#[derive(Debug, Clone)]
pub struct AnvilScoreboard {
    /// The save.
    pub folder: PathBuf,
}

/// The compounds of a list, or none for a list that is not there.
fn compounds<'a>(data: &'a NbtCompound, key: &str) -> impl Iterator<Item = &'a NbtCompound> {
    let list = match data.get(key) {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    };
    list.iter().filter_map(Nbt::as_compound)
}

fn text<'a>(c: &'a NbtCompound, key: &str) -> Option<&'a str> {
    c.get(key).and_then(Nbt::as_str)
}

/// The saved component under `key`, or `None` where orewyn cannot read one.
fn component(saved: &NbtCompound, key: &str) -> Option<Text> {
    let read = saved
        .get(key)
        .map(|nbt| Text::from_component(nbt, &|_| true));
    read.and_then(Result::ok)
}

/// A text as the file holds it. A click that tells a plugin is left out.
fn to_nbt(text: &Text) -> Nbt {
    let plugin = |_: &_| None;
    let component = text.to_component(&plugin);
    component.unwrap_or_else(|_| Nbt::String(text.to_plain()))
}

/// The title of a saved objective or team; its name where the file has none to read.
fn title(saved: &NbtCompound, name: &str) -> Text {
    component(saved, "DisplayName").unwrap_or_else(|| Text::plain(name))
}

/// The changes that build the scoreboard of `data`.
fn changes(data: &NbtCompound) -> Vec<ScoreChange> {
    let mut changes = Vec::new();
    let mut triggers = std::collections::BTreeSet::new();
    for saved in compounds(data, "Objectives") {
        let Some(name) = text(saved, "Name") else {
            continue;
        };
        let trigger = text(saved, "CriteriaName") == Some(TRIGGER);
        if trigger {
            triggers.insert(name);
        }
        let objective = Objective {
            title: title(saved, name),
            hearts: text(saved, "RenderType") == Some("hearts"),
            trigger,
        };
        changes.push(ScoreChange::SetObjective(name.to_owned(), objective));
    }
    for saved in compounds(data, "PlayerScores") {
        let (Some(holder), Some(objective)) = (text(saved, "Name"), text(saved, "Objective"))
        else {
            continue;
        };
        let value = match saved.get("Score") {
            Some(Nbt::Int(value)) => *value,
            _ => 0,
        };
        changes.push(ScoreChange::Score {
            holder: holder.to_owned(),
            objective: objective.to_owned(),
            value,
            add: false,
        });
        // A score is locked unless it says nothing about it.
        let locked = matches!(saved.get("Locked"), Some(Nbt::Byte(v)) if *v != 0);
        if triggers.contains(objective) && !locked {
            changes.push(ScoreChange::SetTrigger {
                holder: holder.to_owned(),
                objective: objective.to_owned(),
                enabled: true,
            });
        }
    }
    if let Some(slots) = data.get("DisplaySlots").and_then(Nbt::as_compound) {
        for (slot, objective) in slots.iter() {
            if let (Ok(slot), Some(objective)) = (Slot::parse(slot), objective.as_str()) {
                changes.push(ScoreChange::Display(slot, Some(objective.to_owned())));
            }
        }
    }
    changes
}

/// An objective over what the file held of it.
fn objective(name: &str, now: &Objective, mut saved: NbtCompound) -> NbtCompound {
    saved.insert("Name", Nbt::String(name.to_owned()));
    // The component of the file may say more than a title holds.
    if saved.get("DisplayName").is_none() || title(&saved, name) != now.title {
        saved.insert("DisplayName", to_nbt(&now.title));
    }
    if now.trigger {
        saved.insert("CriteriaName", Nbt::String(TRIGGER.to_owned()));
    } else if text(&saved, "CriteriaName") == Some(TRIGGER) {
        saved.remove("CriteriaName");
    }
    if now.hearts {
        saved.insert("RenderType", Nbt::String("hearts".to_owned()));
    } else {
        saved.remove("RenderType");
    }
    saved
}

fn list(items: Vec<NbtCompound>) -> Result<Nbt, String> {
    let items = items.into_iter().map(Nbt::Compound).collect();
    NbtList::new(items)
        .map(Nbt::List)
        .map_err(|e| e.to_string())
}

impl AnvilScoreboard {
    fn path(&self) -> PathBuf {
        WorldFolder::new(&self.folder).saved_path(FILE)
    }

    fn data(&self) -> Result<Option<NbtCompound>, AnvilError> {
        read_data(&self.path())
    }
}

impl ScoreboardStore for AnvilScoreboard {
    fn load(&self) -> Result<Option<Scoreboard>, String> {
        let Some(data) = self.data().map_err(|e| e.to_string())? else {
            return Ok(None);
        };
        let mut board = Scoreboard::default();
        let teams = teams::changes(&data).map_err(|why| invalid(&self.path(), &why).to_string())?;
        for change in changes(&data).into_iter().chain(teams) {
            // What is left out would be gone at the next save, so nothing is.
            board
                .apply(change)
                .map_err(|why| invalid(&self.path(), &why).to_string())?;
        }
        board.take_changed();
        Ok(Some(board))
    }

    fn save(&self, board: &Scoreboard) -> Result<(), String> {
        let data = self.data().map_err(|e| e.to_string())?.unwrap_or_default();
        let mut held: BTreeMap<&str, &NbtCompound> = compounds(&data, "Objectives")
            .filter_map(|c| Some((text(c, "Name")?, c)))
            .collect();
        let mut extras: BTreeMap<(&str, &str), &NbtCompound> = compounds(&data, "PlayerScores")
            .filter_map(|c| Some(((text(c, "Objective")?, text(c, "Name")?), c)))
            .collect();
        let mut objectives = Vec::new();
        let mut scores = Vec::new();
        for (name, now) in board.objectives() {
            let saved = held.remove(name.as_str()).cloned().unwrap_or_default();
            objectives.push(objective(name, now, saved));
            for (holder, score) in board.scores(name) {
                let saved = extras.remove(&(name.as_str(), holder.as_str()));
                let mut saved = saved.cloned().unwrap_or_default();
                saved.insert("Name", Nbt::String(holder.clone()));
                saved.insert("Objective", Nbt::String(name.clone()));
                saved.insert("Score", Nbt::Int(score.value));
                // Only the lock of a trigger means something to orewyn.
                if now.trigger {
                    saved.insert("Locked", byte(!score.enabled));
                } else if saved.get("Locked").is_none() {
                    saved.insert("Locked", byte(true));
                }
                scores.push(saved);
            }
        }
        let mut slots = NbtCompound::new();
        for (slot, name) in board.slots() {
            slots.insert(slot.name(), Nbt::String(name.to_owned()));
        }
        let values = vec![
            ("Objectives", list(objectives)?),
            ("PlayerScores", list(scores)?),
            ("DisplaySlots", Nbt::Compound(slots)),
            ("Teams", list(teams::saved(board.teams(), &data))?),
        ];
        write_data(&self.path(), crate::version::DATA_VERSION, values).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests;
