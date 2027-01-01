//! Every packet that can carry text from a player names the events that let a plugin check it,
//! or says why it needs none, in [`LIST`]
//! ([security](../../../../../../docs/design/security.md)).

#[cfg(test)]
mod tests;

use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

const LIST: &str = "schema/java/typed-text.toml";
const EVENTS: &str = "wit/orewyn/player/events.toml";
/// The states in which a player can type: a dialog can be answered in both.
const STATES: [&str; 2] = ["configuration", "play"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    packet: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    state: String,
    name: String,
    #[serde(default)]
    events: Vec<String>,
    why: Option<String>,
}

pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let list: List = parse(root, LIST)?;
    let events: toml::Table = parse(root, EVENTS)?;
    let events = events.get("event").and_then(toml::Value::as_table);
    let current = orewyn_codegen::load(&root.join("schema/java"))?;
    let mut missing = orewyn_codegen::serverbound_with_text(&current.schema, &STATES);
    for entry in &list.packet {
        let (state, name) = (entry.state.as_str(), entry.name.as_str());
        if !missing.remove(&(state, name)) {
            problems.push(format!(
                "{LIST}: {state} {name} is listed twice, or is no serverbound packet with text"
            ));
        }
        let why = entry.why.as_ref().is_some_and(|w| !w.trim().is_empty());
        if entry.events.is_empty() != why {
            problems.push(format!("{LIST}: {name} needs either `events` or `why`"));
        }
        for event in &entry.events {
            if events.is_none_or(|all| !all.contains_key(event)) {
                problems.push(format!("{LIST}: {name} names {event}, which is no event"));
            }
        }
    }
    problems.extend(missing.into_iter().map(|(state, name)| {
        format!(
            "{LIST}: the {state} packet {name} can carry text and is not listed: name the events \
             that let a plugin check it, or say why it needs none"
        )
    }));
    Ok(())
}

fn parse<T: serde::de::DeserializeOwned>(root: &Path, file: &str) -> Result<T> {
    let text = std::fs::read_to_string(root.join(file)).with_context(|| file.to_owned())?;
    toml::from_str(&text).with_context(|| file.to_owned())
}
