//! `host:blocks/write.claim-point` and `release-point`
//! ([ADR-0721](../../../../../docs/adr/ADR-0721-plugins-claim-points-of-interest.md)).

use uuid::Uuid;

use super::share::Limit;
use super::{Op, PointHold, PointsOp, Sender, Worlds, lock_err};
use crate::plugin::contracts::Handle;

/// The most claims and releases of one plugin in one tick.
const MAX_HOLDS: usize = 1024;

impl Worlds {
    /// Asks to take a ticket of a point for a mob at the end of the tick, and returns the
    /// number of the request.
    ///
    /// # Errors
    ///
    /// A handle that is no world, or more claims and releases than a plugin may make in one
    /// tick.
    pub fn claim_point(
        &self,
        by: &Sender<'_>,
        world: Handle,
        mob: Uuid,
        pos: [i32; 3],
    ) -> Result<u64, String> {
        let hold = self.hold(world, mob, pos)?;
        let ticket = self.reply_ticket(by)?;
        let plugin = by.plugin.to_owned();
        let claim = PointsOp::Claim {
            hold,
            plugin,
            ticket,
        };
        self.queue_hold(by, claim)?;
        Ok(ticket)
    }

    /// Asks to give back the ticket that a mob holds, at the end of the tick.
    ///
    /// # Errors
    ///
    /// As [`Worlds::claim_point`].
    pub fn release_point(
        &self,
        by: &Sender<'_>,
        world: Handle,
        mob: Uuid,
        pos: [i32; 3],
    ) -> Result<(), String> {
        let hold = self.hold(world, mob, pos)?;
        self.queue_hold(by, PointsOp::Release(hold))
    }

    fn hold(&self, world: Handle, mob: Uuid, pos: [i32; 3]) -> Result<PointHold, String> {
        let world = self.known(world)?;
        Ok(PointHold { world, mob, pos })
    }

    fn queue_hold(&self, by: &Sender<'_>, op: PointsOp) -> Result<(), String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let (held, _) = q.share.used(by.plugin, Limit::Holds);
        if held >= MAX_HOLDS {
            return Err(format!(
                "a plugin claims and releases at most {MAX_HOLDS} points in one tick"
            ));
        }
        q.share.record(by.plugin, Limit::Holds, 1, 0);
        Self::push_locked(&mut q, by, Op::Points(op));
        Ok(())
    }
}
