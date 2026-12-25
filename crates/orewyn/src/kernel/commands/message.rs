//! `tellraw` and `title`, with vanilla's messages
//! ([ADR i1249](../../../../docs/adr/i1249-message-and-sound-commands.md)).

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::{Invocation, ticks};
use crate::model::{PlayerCommand, Text, TitlePart};
use crate::wire::snbt;

impl State {
    /// The component that `word` writes.
    fn component(&self, word: &str) -> Result<Text, String> {
        // The reader takes a compound, so the component goes in as its only value.
        let held = snbt::parse(&format!("{{v:{word}}}")).ok();
        let held = held.filter(|c| c.iter().count() == 1);
        let nbt = held.as_ref().and_then(|c| c.get("v"));
        let nbt = nbt.ok_or_else(|| format!("Invalid text component: {word}"))?;
        let table = &self.inventories.data.table;
        Text::from_component(nbt, &|id| table.get(id).is_some())
    }

    /// How a message about a change to `who` names them.
    pub(super) fn players_said(&self, who: &[EntityId]) -> String {
        match who {
            [one] => self.player_name(*one),
            many => format!("{} players", many.len()),
        }
    }
}

pub(super) fn tellraw(st: &mut State, by: &Source, i: &Invocation) {
    let who = st.targets(by, i.arg("targets"));
    if who.is_empty() {
        return;
    }
    match st.component(i.arg("message")) {
        Ok(text) => {
            for player in who {
                st.send_command(player, PlayerCommand::Message(text.clone()));
            }
        }
        Err(why) => st.reply(by, &why),
    }
}

/// The times of `title times`, in ticks.
fn times(i: &Invocation) -> Result<[i32; 3], String> {
    let one = |name| Ok::<_, String>(i32::try_from(ticks(i.arg(name))?).unwrap_or(i32::MAX));
    Ok([one("fade-in")?, one("stay")?, one("fade-out")?])
}

/// What was typed, by the order of the syntaxes, and what the sender hears before the
/// players' names.
fn part(st: &State, i: &Invocation) -> Result<(PlayerCommand, &'static str), String> {
    let text = || st.component(i.arg("component"));
    let title = |part| PlayerCommand::TitlePart(part);
    Ok(match i.syntax {
        0 => (title(TitlePart::Clear), "Cleared titles for"),
        1 => (title(TitlePart::Reset), "Reset title options for"),
        2 => (title(TitlePart::Title(text()?)), "Showing new title for"),
        3 => {
            let part = title(TitlePart::Subtitle(text()?));
            (part, "Showing new subtitle for")
        }
        4 => {
            let part = PlayerCommand::ActionBar(text()?);
            (part, "Showing new actionbar title for")
        }
        _ => {
            let part = title(TitlePart::Times(times(i)?));
            (part, "Changed title display times for")
        }
    })
}

pub(super) fn title(st: &mut State, by: &Source, i: &Invocation) {
    let who = st.targets(by, i.arg("targets"));
    if who.is_empty() {
        return;
    }
    let (part, said) = match part(st, i) {
        Ok(found) => found,
        Err(why) => return st.reply(by, &why),
    };
    for &player in &who {
        st.send_command(player, part.clone());
    }
    let to = st.players_said(&who);
    st.success(by, &format!("{said} {to}"));
}
