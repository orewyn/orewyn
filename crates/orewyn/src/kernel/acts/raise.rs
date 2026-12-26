//! The events of the acts that wait.

use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{ActCall, Body};
use crate::kernel::tick::State;

impl State {
    /// The events of what was held back since the last raise, in that order.
    pub(crate) fn act_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.acts.new)
            .into_iter()
            .filter_map(|ticket| {
                let waiting = self.acts.held.get(&ticket)?;
                // Who left since gets no event, and no handle again.
                if !self.members.contains_key(&waiting.player) {
                    self.acts.held.remove(&ticket);
                    return None;
                }
                let (player, act) = (waiting.player, waiting.act.clone());
                Some(New {
                    event: act.event().to_owned(),
                    world: self.members.get(&player).cloned().unwrap_or_default(),
                    region: self.parts.region_of(player).map(|(_, k)| *k),
                    body: Body::Act(ActCall {
                        player: self.handles.ensure(player),
                        act,
                        ticket,
                    }),
                    reply: None,
                })
            })
            .collect()
    }
}
