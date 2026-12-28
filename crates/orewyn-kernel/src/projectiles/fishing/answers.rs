//! What a line that waits does with the answer of the plugins.

use super::bite::dip;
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

    pub(crate) fn apply_bite(&mut self, player: EntityId) -> Result<(), &'static str> {
        let waits = |p| matches!(p, Pending::Bite | Pending::Hook(_));
        self.waiting_line(player, waits, |st, bobber, pending| {
            let Some(e) = st.entities.all.get(&bobber.entity) else {
                return;
            };
            let (world, position) = (e.world().clone(), e.position);
            if let Pending::Hook(target) = pending {
                bobber.phase = Phase::Hooked(target);
                st.show_hooked(bobber, Some(target));
                return;
            }
            st.bite(player, &world, bobber, position);
            let pull = dip(bobber);
            if let Some(e) = st.entities.all.get_mut(&bobber.entity) {
                e.velocity[1] = pull;
            }
        })
    }

    /// A refused bite starts a new wait; a refused hook is flown through.
    pub(crate) fn refuse_bite(&mut self, player: Option<EntityId>) {
        let Some(player) = player else {
            return;
        };
        let waits = |p| matches!(p, Pending::Bite | Pending::Hook(_));
        // The line may be gone by now, which is as good.
        let _gone = self.waiting_line(player, waits, |_, bobber, pending| {
            if let Pending::Hook(target) = pending {
                bobber.passed.push(target);
            } else {
                bobber.until_lured = 0;
                bobber.until_hooked = 0;
            }
        });
    }

    pub(crate) fn apply_miss(&mut self, player: EntityId) -> Result<(), &'static str> {
        let waits = |p| p == Pending::Miss;
        self.waiting_line(player, waits, |st, bobber, _| st.end_bite(bobber))
    }

    /// A refused miss: the fish stays on the hook for another bite.
    pub(crate) fn refuse_miss(&mut self, player: Option<EntityId>) {
        let Some(player) = player else {
            return;
        };
        let waits = |p| p == Pending::Miss;
        let _gone = self.waiting_line(player, waits, |_, bobber, _| {
            bobber.nibble = bobber.random.next_between(20, 40);
        });
    }
}
