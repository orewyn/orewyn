//! Holding an act back, and raising its event.

use super::{Asking, Decided, Held};
use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{Body, EntityActCall};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Hand;

impl State {
    /// Asks the plugins about an act. `Some` says to do it now, with what was decided: nobody
    /// watches it, or it is the allowed one that is being done. `None` says that it waits, and
    /// that nothing may change.
    pub(crate) fn ask_plugins(
        &mut self,
        event: &'static str,
        asking: impl FnOnce(&mut Self) -> Option<Asking>,
    ) -> Option<Decided> {
        if let Some((_, decided)) = self.entity_acts.passing.take_if(|(e, _)| *e == event) {
            return Some(decided);
        }
        if !self.watched(event) {
            return Some(Decided::default());
        }
        let Some(asking) = asking(self) else {
            return Some(Decided::default());
        };
        self.entity_acts.next += 1;
        self.entity_acts.new.push(self.entity_acts.next);
        self.entity_acts.held.insert(self.entity_acts.next, asking);
        None
    }

    /// The hand as it is when a player uses it.
    pub(crate) fn held_as(&mut self, player: EntityId, hand: Hand, hotbar: u8) -> Held {
        let held = self.held_in(player, hand, hotbar);
        let item = held.map_or_else(String::new, |s| s.kind.name.clone());
        Held { hand, hotbar, item }
    }

    /// The events of what was held back since the last raise, in that order.
    pub(crate) fn entity_act_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.entity_acts.new)
            .into_iter()
            .filter_map(|ticket| {
                let asking = self.entity_acts.held.get(&ticket)?;
                // Who left since gets no event.
                if asking
                    .player
                    .is_some_and(|p| !self.members.contains_key(&p))
                {
                    self.entity_acts.held.remove(&ticket);
                    return None;
                }
                let act = asking.act.clone();
                let region = match asking.player {
                    Some(player) => self.parts.region_of(player).map(|(_, k)| *k),
                    None => self.impact_region(&asking.world, &asking.intent),
                };
                Some(New {
                    event: act.event().to_owned(),
                    world: asking.world.clone(),
                    region,
                    body: Body::EntityAct(EntityActCall { act, ticket }),
                    reply: None,
                })
            })
            .collect()
    }
}
