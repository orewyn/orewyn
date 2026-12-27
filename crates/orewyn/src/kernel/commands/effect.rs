//! `effect`: gives status effects and takes them away, with vanilla's messages.

use super::Source;
use crate::kernel::combat::{Effect, EffectInstance, INFINITE};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::{ArgKind, Invocation};

/// The longest time that a command takes, in seconds.
const LONGEST: i32 = 1_000_000;

/// Vanilla's ticks for the seconds of a command: an instant effect counts in ticks.
fn duration(effect: Effect, seconds: &str) -> Result<i32, String> {
    if seconds == "infinite" {
        return Ok(INFINITE);
    }
    if seconds.is_empty() {
        return Ok(if effect.is_instant() { 1 } else { 600 });
    }
    let seconds = seconds.parse::<i32>().ok();
    let seconds = seconds.filter(|s| (1..=LONGEST).contains(s));
    let seconds = seconds.ok_or_else(|| format!("The time is 1 to {LONGEST} or infinite"))?;
    Ok(if effect.is_instant() {
        seconds
    } else {
        seconds * 20
    })
}

fn named(word: &str) -> Result<Effect, String> {
    Effect::from_name(word).ok_or_else(|| format!("Unknown effect: {word}"))
}

/// The instance that `give` describes.
fn described(i: &Invocation) -> Result<EffectInstance, String> {
    let effect = named(i.arg("effect"))?;
    let amplifier = i.arg("amplifier").parse().unwrap_or(0);
    let time = duration(effect, i.arg("seconds"))?;
    let mut out = EffectInstance::new(effect, amplifier, time);
    out.particles = i.arg("hide-particles") != "true";
    Ok(out)
}

impl State {
    fn is_player(&self, id: EntityId) -> bool {
        self.players.values().any(|&p| p == id)
    }

    /// How a message names `who`.
    fn named_targets(&self, who: &[EntityId]) -> String {
        match who {
            [one] if self.is_player(*one) => self.player_name(*one),
            [one] => self.entity_name(*one),
            many => format!("{} targets", many.len()),
        }
    }

    /// Gives a player or a mob the effect, and says whether that changed anything.
    fn give_either(&mut self, id: EntityId, new: EffectInstance) -> bool {
        if self.is_player(id) {
            self.give_effect_to(id, new)
        } else {
            self.give_mob_effect(id, new)
        }
    }

    /// Takes one effect, or all of them, off a player or a mob, and says whether it had any.
    fn take_either(&mut self, id: EntityId, only: Option<Effect>) -> bool {
        if self.is_player(id) {
            self.take_effects(id, only)
        } else {
            self.take_mob_effects(id, only)
        }
    }

    fn give_effect(&mut self, by: &Source, who: &[EntityId], new: &EffectInstance) {
        let changed: Vec<EntityId> = who
            .iter()
            .copied()
            .filter(|&e| self.give_either(e, new.clone()))
            .collect();
        if changed.is_empty() {
            let why = "Unable to apply this effect (target is either immune to effects, or has \
                       something stronger)";
            return self.reply(by, why);
        }
        let to = self.named_targets(&changed);
        self.success(by, &format!("Applied effect {} to {to}", new.effect.name()));
    }

    fn take_away(&mut self, by: &Source, who: &[EntityId], only: Option<Effect>) {
        let changed: Vec<EntityId> = who
            .iter()
            .copied()
            .filter(|&e| self.take_either(e, only))
            .collect();
        let message = match (only, changed.is_empty()) {
            (None, true) => "Target has no effects to remove".to_owned(),
            (Some(_), true) => "Target doesn't have the requested effect".to_owned(),
            (None, false) => format!("Removed every effect from {}", self.named_targets(&changed)),
            (Some(effect), false) => format!(
                "Removed effect {} from {}",
                effect.name(),
                self.named_targets(&changed)
            ),
        };
        if changed.is_empty() {
            self.reply(by, &message);
        } else {
            self.success(by, &message);
        }
    }
}

pub(super) fn effect(st: &mut State, by: &Source, i: &Invocation) {
    let who = match i.args.get("targets") {
        Some(word) => st.some_of(by, &ArgKind::Entities, word),
        None => match by.executor {
            Some(e) => vec![e],
            None => return st.reply(by, "An entity is required to run this command here"),
        },
    };
    if who.is_empty() {
        return;
    }
    // Only `give` has a required effect among the syntaxes before the first `clear`.
    if i.syntax < GIVES {
        match described(i) {
            Ok(new) => st.give_effect(by, &who, &new),
            Err(why) => st.reply(by, &why),
        }
    } else {
        match i.args.get("effect").map(|w| named(w)).transpose() {
            Ok(only) => st.take_away(by, &who, only),
            Err(why) => st.reply(by, &why),
        }
    }
}

/// How many syntaxes of the command give.
const GIVES: usize = 4;
