//! Doing what nothing cancelled, if it still can be done.

use super::{Intent, Waiting};
use crate::kernel::events::chain::Applied;
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{ActCall, Datum, PlayerAct};
use crate::kernel::tick::State;
use crate::model::SignEdit;

/// The value that the plugins decided for a field, if any did.
fn decided<'r>(res: &'r Resolution, field: &str) -> Option<&'r Datum> {
    res.winners.contains_key(field).then_some(())?;
    let found = res.fields.iter().find(|f| f.field == field)?;
    found.values.first()
}

fn int(res: &Resolution, field: &str, unless: i64) -> i64 {
    match decided(res, field) {
        Some(Datum::Int(v)) => *v,
        _ => unless,
    }
}

fn strings(res: &Resolution, field: &str, unless: &[String]) -> Vec<String> {
    match decided(res, field) {
        Some(Datum::Strings(v)) => v.clone(),
        _ => unless.to_vec(),
    }
}

impl State {
    pub(crate) fn apply_act(&mut self, world: &str, call: &ActCall, res: &Resolution) -> Applied {
        let Some(waiting) = self.acts.held.remove(&call.ticket) else {
            return Applied::Refused("it is not waiting".to_owned());
        };
        let player = waiting.player;
        let here = self.members.get(&player).is_some_and(|w| w == world);
        if !here || self.deaths.is_dead(player) {
            self.undo(&waiting);
            return Applied::Refused("the player left the world or died".to_owned());
        }
        match self.perform(world, waiting, res) {
            Ok(()) => Applied::Ok(Vec::new()),
            Err(why) => Applied::Refused(why.to_owned()),
        }
    }

    fn perform(
        &mut self,
        world: &str,
        waiting: Waiting,
        res: &Resolution,
    ) -> Result<(), &'static str> {
        let Waiting {
            player,
            act,
            intent,
        } = waiting;
        match (act, intent) {
            (PlayerAct::StepOn { block, .. }, Intent::Press) => {
                self.acts.answer(player, block, true);
            }
            (PlayerAct::StepOn { block, .. }, Intent::Trample) => {
                self.turn_to_dirt(player, block);
            }
            (
                PlayerAct::EditSign {
                    block,
                    front,
                    lines,
                },
                Intent::Sign,
            ) => {
                let mut lines = strings(res, "lines", &lines);
                lines.resize(4, String::new());
                let lines = lines.try_into().map_err(|_| "a sign has four lines")?;
                if self.sign_state(world, block).waxed
                    || self.may_change_all(player, [block]).is_err()
                    || !self.edit_sign(world, block, &SignEdit::Lines { front, lines })
                {
                    self.resend_sign(world, block);
                    return Err("the sign cannot be edited any more");
                }
            }
            (PlayerAct::RenameItem { name, .. }, Intent::Rename(window)) => {
                let new = match decided(res, "name") {
                    Some(Datum::Str(new)) => new.clone(),
                    _ => name.clone(),
                };
                return self.settle_name(player, (window, &name), Some(new));
            }
            (PlayerAct::EditBook { slot, pages, title }, Intent::Book(book)) => {
                if self.writable_book(player, slot).as_ref() != Some(&book) {
                    self.show_window(player);
                    return Err("the book is gone");
                }
                let pages = strings(res, "pages", &pages);
                let title = title.map(|t| match decided(res, "title") {
                    Some(Datum::Str(new)) => new.clone(),
                    _ => t,
                });
                self.write_book(player, slot, &pages, title.as_deref());
            }
            (PlayerAct::TakeLecternBook { .. }, Intent::TakeBook(open)) => {
                return self.take_book_now(player, &open);
            }
            (PlayerAct::Enchant { button, cost, .. }, Intent::Enchant { open, item }) => {
                let cost = int(res, "cost", cost.into());
                let cost = u32::try_from(cost).unwrap_or(0);
                return self.enchant_now(player, &open, &item, button.into(), cost);
            }
            (PlayerAct::Experience { amount, levels, .. }, Intent::Experience) => {
                let amount = int(res, "amount", amount);
                self.apply_experience(player, amount, levels);
            }
            _ => return Err("the act does not fit what waits"),
        }
        Ok(())
    }

    /// A cancel, or a refusal: nothing happened, and the client is shown that.
    pub(crate) fn cancel_act(&mut self, call: &ActCall) {
        if let Some(waiting) = self.acts.held.remove(&call.ticket) {
            self.undo(&waiting);
        }
    }

    fn undo(&mut self, waiting: &Waiting) {
        let player = waiting.player;
        match &waiting.act {
            PlayerAct::StepOn { block, .. } => self.acts.answer(player, *block, false),
            PlayerAct::EditSign { block, .. } => {
                if let Some(world) = self.members.get(&player).cloned() {
                    self.resend_sign(&world, *block);
                }
            }
            PlayerAct::RenameItem { name, .. } => {
                if let Intent::Rename(window) = waiting.intent {
                    // A refusal keeps the name that the anvil had.
                    let _ = self.settle_name(player, (window, name), None);
                }
            }
            // The client changed the book on its own.
            PlayerAct::EditBook { .. } => self.show_window(player),
            PlayerAct::TakeLecternBook { .. }
            | PlayerAct::Enchant { .. }
            | PlayerAct::Experience { .. } => {}
        }
    }
}
