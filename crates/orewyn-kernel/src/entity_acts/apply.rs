//! Doing what nothing cancelled, if it still can be done, and putting the client right where
//! something did.

use super::{Asking, Decided, Held, Intent};
use crate::kernel::events::chain::Applied;
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{Datum, EntityAct, EntityActCall};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

const GONE: &str = "it can no longer be done";

fn number(res: &Resolution, field: &str) -> Option<u32> {
    if !res.winners.contains_key(field) {
        return None;
    }
    let found = res.fields.iter().find(|f| f.field == field);
    match found.and_then(|f| f.values.first()) {
        Some(Datum::Int(value)) => u32::try_from(*value).ok(),
        _ => None,
    }
}

impl State {
    pub(crate) fn apply_entity_act(
        &mut self,
        world: &str,
        call: &EntityActCall,
        res: &Resolution,
    ) -> Applied {
        let Some(asking) = self.entity_acts.held.remove(&call.ticket) else {
            return Applied::Refused("it is not waiting".to_owned());
        };
        let player = asking.player;
        match self.decide_act(world, call, asking, res) {
            Ok(()) => Applied::Ok(Vec::new()),
            Err(why) => {
                if let Some(player) = player {
                    self.free_line(Some(player));
                    self.show_window(player);
                }
                Applied::Refused(why.to_owned())
            }
        }
    }

    /// A cancel, or a refusal: nothing happened, and the client is shown that.
    pub(crate) fn cancel_entity_act(&mut self, call: &EntityActCall) {
        let Some(asking) = self.entity_acts.held.remove(&call.ticket) else {
            return;
        };
        if let Some(player) = asking.player {
            self.show_window(player);
        }
        match asking.intent {
            Intent::Impact(impacted) => self.refuse_impact(*impacted),
            Intent::Reel { .. } => self.free_line(asking.player),
            Intent::Bite | Intent::Hook => self.refuse_bite(asking.player),
            Intent::Miss => self.refuse_miss(asking.player),
            _ => {}
        }
    }

    fn decide_act(
        &mut self,
        world: &str,
        call: &EntityActCall,
        asking: Asking,
        res: &Resolution,
    ) -> Result<(), &'static str> {
        let speed = number(res, "speed").map(|s| f64::from(s) / 1000.0);
        // Without a plugin's number, a reel brings the experience that was asked about.
        let experience = number(res, "experience").or(match call.act {
            EntityAct::Fish { experience, .. } => Some(experience),
            _ => None,
        });
        let field = match asking.intent {
            Intent::Reel { .. } => "catch",
            _ => "drops",
        };
        let decided = Decided {
            drops: Some(self.decided_drops(&asking.loot, res, field)),
            experience,
            speed,
        };
        // A projectile flies on without its shooter.
        if let Intent::Impact(impacted) = asking.intent {
            return self.apply_impact(*impacted);
        }
        if let Intent::Break(broken) = asking.intent {
            return self.apply_unprompted(world, broken);
        }
        if let Intent::Blast(what) = asking.intent {
            return self.apply_blasted(world, what);
        }
        let player = asking.player.ok_or(GONE)?;
        let here = self.members.get(&player).is_some_and(|w| w == world);
        if !here || self.deaths.is_dead(player) {
            return Err("the player left the world or died");
        }
        let event = call.act.event();
        match asking.intent {
            Intent::Leash(leashing) => self.apply_leash(player, &leashing),
            Intent::Placed(change) => self.apply_placed(player, &change),
            Intent::Bite | Intent::Hook => self.apply_bite(player),
            Intent::Miss => self.apply_miss(player),
            intent => {
                self.entity_acts.passing = Some((event, decided));
                let done = self.act_again(player, intent);
                // The act asks on its way, which takes the decision: else it did not happen.
                match (done, self.entity_acts.passing.take()) {
                    (Ok(()), None) => Ok(()),
                    (Err(why), _) => Err(why),
                    _ => Err(GONE),
                }
            }
        }
    }

    fn still_holds(&mut self, player: EntityId, held: &Held) -> Result<(), &'static str> {
        let now = self.held_as(player, held.hand, held.hotbar);
        (now.item == held.item)
            .then_some(())
            .ok_or("the item is gone")
    }

    /// Runs the code of an act once more, which now passes its question.
    fn act_again(&mut self, player: EntityId, intent: Intent) -> Result<(), &'static str> {
        match intent {
            Intent::Shear { target, held } => {
                self.still_holds(player, &held)?;
                self.handwork(player, target, held.hand, Some(held.hotbar));
            }
            Intent::Cast { held, look } => {
                self.still_holds(player, &held)?;
                if self.has_line(player) {
                    return Err("a line is out already");
                }
                self.throw(player, held.hand, held.hotbar, look);
            }
            Intent::Reel { held } => {
                self.still_holds(player, &held)?;
                if !self.has_line(player) {
                    return Err("the line is gone");
                }
                self.free_line(Some(player));
                self.throw(player, held.hand, held.hotbar, [0.0; 2]);
            }
            Intent::Throw { held, look } => {
                self.still_holds(player, &held)?;
                self.throw(player, held.hand, held.hotbar, look);
            }
            Intent::Release { draw, ticks, look } => self.release_draw(player, draw, ticks, look),
            Intent::Hang {
                used,
                hotbar,
                item,
                creative,
            } => {
                let hand = used.hand;
                self.still_holds(
                    player,
                    &Held {
                        hand,
                        hotbar,
                        item: item.clone(),
                    },
                )?;
                let placed = self.place_entity(player, &used, hotbar, &item, creative);
                placed.map_err(|_| "there is no room for it any more")?;
            }
            // Done above.
            Intent::Leash(_)
            | Intent::Placed(_)
            | Intent::Break(_)
            | Intent::Blast(_)
            | Intent::Impact(_)
            | Intent::Bite
            | Intent::Hook
            | Intent::Miss => return Err(GONE),
        }
        Ok(())
    }
}
