//! What a line that waits does with the answer of the plugins.

use super::plugins::Pending;
use super::{Bobber, Phase};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Runs `step` on the line of a player for which `pending` waits.
    fn waiting_line(
        &mut self,
        player: EntityId,
        waits: impl Fn(Pending) -> bool,
        step: impl FnOnce(&mut Self, &mut Bobber, Pending),
    ) -> Result<(), &'static str> {
        let bobber = self.projectiles.bobbers.remove(&player);
        let mut bobber = bobber.ok_or("the line is gone")?;
        let pending = bobber.pending.filter(|&p| waits(p));
        if let Some(pending) = pending {
            bobber.pending = None;
            step(self, &mut bobber, pending);
        }
        self.projectiles.bobbers.insert(player, bobber);
        pending.map(|_| ()).ok_or("the line changed")
    }

    /// Lets a line that waits for a reel go on.
    pub(crate) fn free_line(&mut self, player: Option<EntityId>) {
        let line = player.and_then(|p| self.projectiles.bobbers.get_mut(&p));
        if let Some(bobber) = line {
            bobber.pending = bobber.pending.filter(|&p| p != Pending::Reel);
        }
    }

    pub(crate) fn hook_line(&mut self, player: EntityId) -> Result<(), &'static str> {
        let waits = |p| matches!(p, Pending::Hook(_));
        self.waiting_line(player, waits, |st, bobber, pending| {
            let (Some(_), Pending::Hook(target)) = (st.entities.all.get(&bobber.entity), pending)
            else {
                return;
            };
            bobber.phase = Phase::Hooked(target);
            st.show_hooked(bobber, Some(target));
        })
    }

    /// A refused hook is flown through.
    pub(crate) fn refuse_hook(&mut self, player: Option<EntityId>) {
        let Some(player) = player else {
            return;
        };
        let waits = |p| matches!(p, Pending::Hook(_));
        // The line may be gone by now, which is as good.
        let _gone = self.waiting_line(player, waits, |_, bobber, pending| {
            if let Pending::Hook(target) = pending {
                bobber.passed.push(target);
            }
        });
    }
}
