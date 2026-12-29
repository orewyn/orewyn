//! `experience` (`xp`): gives, sets and asks the experience of players, with vanilla's
//! messages.

use super::Source;
use crate::kernel::events::wire::ExperienceCause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::{ArgKind, Invocation};
use crate::model::points_for_next_level;

/// The syntaxes of `add` come first, then those of `set`, then `query`.
const SET: usize = 2;
const QUERY: usize = 4;

pub(super) fn experience(st: &mut State, by: &Source, i: &Invocation) {
    let levels = i.arg("unit") == "levels";
    if i.syntax == QUERY {
        return st.query_experience(by, i.arg("target"), levels);
    }
    let mut who = st.targets(by, i.arg("targets"));
    if who.is_empty() {
        return;
    }
    // The syntax takes no other word.
    let amount = i.arg("amount").parse::<i32>().unwrap_or(0);
    let done = if i.syntax < SET {
        for &player in &who {
            let cause = ExperienceCause::Command;
            st.change_experience(player, amount.into(), levels, cause);
        }
        "Gave"
    } else {
        who.retain(|&p| st.set_amount(p, amount.unsigned_abs(), levels));
        if who.is_empty() {
            let why = "Cannot set experience points above the maximum points for the player's \
                       current level";
            return st.reply(by, why);
        }
        "Set"
    };
    let unit = if levels { "levels" } else { "points" };
    let to = match who.as_slice() {
        [one] => st.player_name(*one),
        many => format!("{} players", many.len()),
    };
    let word = if i.syntax < SET { "to" } else { "on" };
    st.result(who.len());
    st.success(
        by,
        &format!("{done} {amount} experience {unit} {word} {to}"),
    );
}

impl State {
    /// Sets the level, or the points into it. False if the level holds no such points.
    fn set_amount(&mut self, player: EntityId, amount: u32, levels: bool) -> bool {
        if levels {
            self.set_experience(player, Some(amount), None);
            return true;
        }
        let needed = points_for_next_level(self.experience(player).level);
        if amount >= needed {
            return false;
        }
        #[expect(clippy::cast_precision_loss, reason = "Java float arithmetic")]
        let progress = amount as f32 / needed as f32;
        self.set_experience(player, None, Some(progress));
        true
    }

    fn query_experience(&mut self, by: &Source, target: &str, levels: bool) {
        let Some(&player) = self.some_of(by, &ArgKind::Player, target).first() else {
            return;
        };
        let bar = self.experience(player);
        let (value, unit) = if levels {
            (bar.level, "levels")
        } else {
            #[expect(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "Java float arithmetic"
            )]
            let points = (bar.progress * points_for_next_level(bar.level) as f32) as u32;
            (points, "points")
        };
        let name = self.player_name(player);
        self.result(value);
        self.answer(by, &format!("{name} has {value} experience {unit}"));
    }
}
