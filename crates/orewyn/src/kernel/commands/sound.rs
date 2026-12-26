//! `playsound` and `stopsound`, with vanilla's messages
//! ([ADR-0496](../../../../docs/adr/ADR-0496-message-and-sound-commands.md)).

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::Invocation;
use crate::model::{
    NamedSound, PlayerCommand, SoundCategory, SoundFrom, hash_bytes, is_sound_name,
};

/// How far a sound of volume 1 is heard, in blocks.
const RANGE: f64 = 16.0;

/// The sound with its namespace.
fn full_name(word: &str) -> Result<String, String> {
    if !is_sound_name(word) {
        return Err(format!("Invalid sound: {word}"));
    }
    Ok(if word.contains(':') {
        word.to_owned()
    } else {
        format!("minecraft:{word}")
    })
}

/// Where a listener at `feet` hears a sound from `at`, and how loud: one too far away is
/// heard from 2 blocks towards it at the least volume, or not at all.
fn heard(feet: [f64; 3], at: [f64; 3], volume: f32, least: f32) -> Option<([f64; 3], f32)> {
    let range = f64::from(volume.max(1.0)) * RANGE;
    let towards = [0, 1, 2].map(|i| at[i] - feet[i]);
    let distance = towards.iter().map(|d| d * d).sum::<f64>().sqrt();
    if distance <= range {
        return Some((at, volume));
    }
    let near = [0, 1, 2].map(|i| feet[i] + towards[i] / distance * 2.0);
    (least > 0.0).then_some((near, least))
}

impl State {
    /// The players that `playsound` names, or the one that runs it.
    fn listeners(&mut self, by: &Source, i: &Invocation) -> Vec<EntityId> {
        if let Some(word) = i.args.get("targets") {
            return self.targets(by, word);
        }
        let player = by
            .executor
            .filter(|e| self.players.values().any(|p| p == e));
        if player.is_none() {
            self.reply(by, "A player is required to run this command here");
        }
        player.into_iter().collect()
    }

    /// Plays `sound` at `at` to those of `who` who hear it; how many did.
    fn play_to(
        &mut self,
        who: &[EntityId],
        at: [f64; 3],
        sound: &NamedSound,
        least: f32,
    ) -> Vec<EntityId> {
        let mut reached = Vec::new();
        for &player in who {
            let Some(feet) = self.feet_of(player) else {
                continue;
            };
            let Some((from, volume)) = heard(feet, at, sound.volume, least) else {
                continue;
            };
            let sound = NamedSound {
                volume,
                ..sound.clone()
            };
            self.send_command(player, PlayerCommand::Sound(SoundFrom::Place(from), sound));
            reached.push(player);
        }
        reached
    }
}

pub(super) fn playsound(st: &mut State, by: &Source, i: &Invocation) {
    let name = match full_name(i.arg("sound")) {
        Ok(name) => name,
        Err(why) => return st.reply(by, &why),
    };
    let who = st.listeners(by, i);
    if who.is_empty() {
        return;
    }
    let number = |arg, default| i.arg(arg).parse::<f32>().unwrap_or(default);
    let at = match i.args.get("pos") {
        Some(word) => st.vec3(by, word, true),
        None => Some(by.position),
    };
    let Some(at) = at else {
        return st.reply(by, "That position is not one");
    };
    let category = SoundCategory::from_name(i.arg("source"));
    let seed = [st.tick.to_le_bytes().as_slice(), name.as_bytes()].concat();
    let sound = NamedSound {
        name,
        category: category.unwrap_or(SoundCategory::Master),
        volume: number("volume", 1.0),
        pitch: number("pitch", 1.0),
        seed: hash_bytes(&seed).cast_signed(),
    };
    let reached = st.play_to(&who, at, &sound, number("min-volume", 0.0));
    if reached.is_empty() {
        return st.reply(by, "The sound is too far away to be heard");
    }
    let to = st.players_said(&reached);
    st.success(by, &format!("Played sound {} to {to}", sound.name));
}

pub(super) fn stopsound(st: &mut State, by: &Source, i: &Invocation) {
    let source = i.arg("source");
    let category = SoundCategory::from_name(source);
    if category.is_none() && !matches!(source, "" | "*") {
        return st.reply(by, &format!("Unknown sound source: {source}"));
    }
    let name = match i.args.get("sound").map(|w| full_name(w)).transpose() {
        Ok(name) => name,
        Err(why) => return st.reply(by, &why),
    };
    let who = st.targets(by, i.arg("targets"));
    if who.is_empty() {
        return;
    }
    let command = PlayerCommand::StopSound {
        name: name.clone(),
        category,
    };
    for player in who {
        st.send_command(player, command.clone());
    }
    let said = match (category, name) {
        (Some(_), Some(name)) => format!("Stopped sound '{name}' on source '{source}'"),
        (Some(_), None) => format!("Stopped all '{source}' sounds"),
        (None, Some(name)) => format!("Stopped sound '{name}'"),
        (None, None) => "Stopped all sounds".to_owned(),
    };
    st.success(by, &said);
}
