//! A packet budget for one connection in play
//! ([ADR-0116](../../../docs/adr/ADR-0116-security-standards-and-their-guard-rails.md)).
//!
//! Every packet of a client costs the instance work and a place in a queue
//! that all players share, so one client must not send without end. The
//! budget is a token bucket: it refills at the configured rate and holds at
//! most [`BURST_SECONDS`] seconds of it, so a short burst after a stall
//! passes and a flood does not.

use std::time::{Duration, Instant};

/// The seconds of packets that a client may send at once after it was quiet.
pub(crate) const BURST_SECONDS: u64 = 7;

/// Thousandths of a packet, so a refill of less than one packet is not lost.
const SCALE: u64 = 1000;

/// How many packets a client may still send.
#[derive(Debug)]
pub(crate) struct PacketBudget {
    /// Thousandths of a packet that refill each millisecond: the packets a second.
    rate: u64,
    /// The most thousandths that the budget holds.
    capacity: u64,
    /// Thousandths that are left.
    left: u64,
    /// When `left` was last refilled.
    refilled: Instant,
}

impl PacketBudget {
    /// A full budget of `per_second` packets a second, counted from `now`.
    pub(crate) fn new(per_second: u32, now: Instant) -> Self {
        let rate = u64::from(per_second);
        let capacity = rate.saturating_mul(BURST_SECONDS).saturating_mul(SCALE);
        Self {
            rate,
            capacity,
            left: capacity,
            refilled: now,
        }
    }

    /// The configured packets a second.
    pub(crate) fn per_second(&self) -> u32 {
        u32::try_from(self.rate).unwrap_or(u32::MAX)
    }

    /// The share of the budget that was used up at the last take, 0 to 100.
    pub(crate) fn used_percent(&self) -> u32 {
        let used = self.capacity.saturating_sub(self.left);
        let percent = used.saturating_mul(100).checked_div(self.capacity);
        percent.and_then(|p| u32::try_from(p).ok()).unwrap_or(100)
    }

    /// Takes one packet from the budget at `now`. Returns `false` when the
    /// client is over its budget.
    pub(crate) fn take(&mut self, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.refilled);
        let millis = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        if millis > 0 {
            self.left = self
                .left
                .saturating_add(millis.saturating_mul(self.rate))
                .min(self.capacity);
            self.refilled = self
                .refilled
                .checked_add(Duration::from_millis(millis))
                .unwrap_or(now);
        }
        match self.left.checked_sub(SCALE) {
            Some(left) => {
                self.left = left;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use orewyn_model::clock::{Clock as _, ManualClock};

    use super::*;

    fn taken(budget: &mut PacketBudget, at: Instant, tries: u64) -> u64 {
        (0..tries).map(|_| u64::from(budget.take(at))).sum()
    }

    #[test]
    fn a_burst_passes_and_a_flood_does_not() {
        let start = ManualClock::new(SystemTime::UNIX_EPOCH).now();
        let mut budget = PacketBudget::new(100, start);
        // The burst is seven seconds of packets; the rest is refused.
        assert_eq!(taken(&mut budget, start, 1000), 100 * BURST_SECONDS);
        assert!(!budget.take(start));
    }

    #[test]
    fn the_budget_refills_at_the_rate() {
        let start = ManualClock::new(SystemTime::UNIX_EPOCH).now();
        let mut budget = PacketBudget::new(100, start);
        taken(&mut budget, start, 1000);
        let later = start + Duration::from_millis(250);
        assert_eq!(taken(&mut budget, later, 1000), 25);
        // A steady client at the rate is never refused.
        let mut at = later;
        for _ in 0..10_000 {
            at += Duration::from_millis(10);
            assert!(budget.take(at));
        }
    }

    #[test]
    fn a_long_pause_gives_no_more_than_the_burst() {
        let start = ManualClock::new(SystemTime::UNIX_EPOCH).now();
        let mut budget = PacketBudget::new(10, start);
        let later = start + Duration::from_hours(1);
        assert_eq!(taken(&mut budget, later, 1000), 10 * BURST_SECONDS);
    }

    #[test]
    fn a_slow_trickle_keeps_its_fractions() {
        let start = ManualClock::new(SystemTime::UNIX_EPOCH).now();
        let mut budget = PacketBudget::new(1, start);
        taken(&mut budget, start, 100);
        // One packet a second refills a thousandth each millisecond.
        let mut at = start;
        let mut passed = 0;
        for _ in 0..3000 {
            at += Duration::from_millis(1);
            passed += u64::from(budget.take(at));
        }
        assert_eq!(passed, 3);
    }
}
