//! Keeping out whoever guesses the password of an admin listener. An address
//! here is what [`network`] counts as one, and all of loopback is one. Loopback
//! is where the admin comes from, also through a tunnel, so it is slowed and
//! never refused
//! ([ADR-0536](../../../../docs/adr/ADR-0536-loopback-is-never-locked-out.md)).

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::clock::Clock;
use crate::net::address::network;

/// Wrong passwords before an address is refused, or loopback is slowed.
pub(crate) const MAX_FAILURES: u32 = 5;
/// How long the failures of an address count, from the last one.
const WINDOW: Duration = Duration::from_mins(5);
/// Most doublings of the delay on loopback, from one second. The longest stays
/// under the time a client has to log in.
const MAX_DOUBLINGS: u32 = 3;
/// Most addresses remembered. When full, a new address takes the place of the
/// one with the fewest failures, the oldest of those.
const MAX_ADDRESSES: usize = 1024;

pub(crate) struct Guard {
    clock: Arc<dyn Clock>,
    failures: Mutex<BTreeMap<u128, (u32, Instant)>>,
}

/// What the failures of an address count under.
fn key(address: IpAddr) -> u128 {
    if address.to_canonical().is_loopback() {
        network(Ipv6Addr::LOCALHOST.into())
    } else {
        network(address)
    }
}

impl Guard {
    pub(crate) fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            failures: Mutex::default(),
        }
    }

    pub(crate) fn locked(&self, address: IpAddr) -> bool {
        if address.to_canonical().is_loopback() {
            return false;
        }
        let all = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        let now = self.clock.now();
        all.get(&key(address)).is_some_and(|(n, at)| {
            *n >= MAX_FAILURES && now.saturating_duration_since(*at) < WINDOW
        })
    }

    /// Counts a wrong password. Returns how long to hold back the answer, which
    /// is zero except for loopback after [`MAX_FAILURES`].
    pub(crate) fn failed(&self, address: IpAddr) -> Duration {
        let mut all = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        let counted = key(address);
        let now = self.clock.now();
        all.retain(|_, (_, at)| now.saturating_duration_since(*at) < WINDOW);
        if all.len() >= MAX_ADDRESSES && !all.contains_key(&counted) {
            let least = all.iter().min_by_key(|(_, entry)| **entry).map(|(a, _)| *a);
            if let Some(a) = least {
                all.remove(&a);
            }
        }
        let entry = all.entry(counted).or_insert((0, now));
        *entry = (entry.0.saturating_add(1), now);
        match entry.0.checked_sub(MAX_FAILURES + 1) {
            Some(over) if address.to_canonical().is_loopback() => {
                Duration::from_secs(1 << over.min(MAX_DOUBLINGS))
            }
            _ => Duration::ZERO,
        }
    }

    /// A right password clears the count.
    pub(crate) fn passed(&self, address: IpAddr) {
        let mut all = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        all.remove(&key(address));
    }
}

/// Compares without stopping at the first difference, so that the time does
/// not tell how much of a password was right. The length is not hidden.
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;
    use std::time::SystemTime;

    use super::*;
    use crate::clock::ManualClock;

    fn guard_on(clock: &Arc<ManualClock>) -> Guard {
        Guard::new(Arc::<ManualClock>::clone(clock))
    }

    #[test]
    fn the_addresses_of_one_ipv6_64_are_locked_together() {
        let guard = guard_on(&ManualClock::new(SystemTime::UNIX_EPOCH));
        let host = |net: u16, n: u16| IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, net, 0, 0, 0, n));
        for n in 0..5 {
            guard.failed(host(0, n));
        }
        assert!(guard.locked(host(0, 100)));
        assert!(!guard.locked(host(1, 0)));
    }

    #[test]
    fn loopback_is_slowed_and_never_locked() {
        let guard = guard_on(&ManualClock::new(SystemTime::UNIX_EPOCH));
        let loopback: [IpAddr; 4] = [
            Ipv4Addr::LOCALHOST.into(),
            Ipv4Addr::new(127, 9, 9, 9).into(),
            Ipv6Addr::LOCALHOST.into(),
            Ipv4Addr::LOCALHOST.to_ipv6_mapped().into(),
        ];
        // One count for all of them.
        let delays: Vec<u64> = (0..11)
            .map(|n| guard.failed(loopback[n % 4]).as_secs())
            .collect();
        assert_eq!(delays, [0, 0, 0, 0, 0, 1, 2, 4, 8, 8, 8]);
        assert!(loopback.iter().all(|a| !guard.locked(*a)));
        guard.passed(loopback[0]);
        assert_eq!(guard.failed(loopback[1]), Duration::ZERO);
    }

    #[test]
    fn a_full_table_keeps_a_lockout() {
        let guard = guard_on(&ManualClock::new(SystemTime::UNIX_EPOCH));
        let host = |n: u32| IpAddr::from((0x0a00_0000 + n).to_be_bytes());
        for _ in 0..MAX_FAILURES {
            assert_eq!(guard.failed(host(0)), Duration::ZERO);
        }
        for n in 1..=u32::try_from(MAX_ADDRESSES).unwrap_or(u32::MAX) {
            guard.failed(host(n));
        }
        assert!(guard.locked(host(0)));
        guard.passed(host(0));
        assert!(!guard.locked(host(0)));
    }

    #[test]
    fn a_lockout_ends_after_its_window() {
        let clock = ManualClock::new(SystemTime::UNIX_EPOCH);
        let guard = guard_on(&clock);
        let address = IpAddr::from([10, 0, 0, 1]);
        for _ in 0..MAX_FAILURES {
            guard.failed(address);
        }
        clock.advance(WINDOW.saturating_sub(Duration::from_millis(1)));
        assert!(guard.locked(address));
        clock.advance(Duration::from_millis(1));
        assert!(!guard.locked(address));
    }
}
