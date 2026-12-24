//! Keeping out whoever guesses the password of an admin listener. An address
//! here is what [`network`] counts as one.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

use crate::net::address::network;

/// Wrong passwords before an address is refused.
pub(crate) const MAX_FAILURES: u32 = 5;
/// How long the failures of an address count, from the last one.
const WINDOW: Duration = Duration::from_mins(5);
/// Most addresses remembered. When full, a new address takes the place of the
/// one that failed longest ago.
const MAX_ADDRESSES: usize = 1024;

#[derive(Default)]
pub(crate) struct Guard {
    failures: Mutex<BTreeMap<u128, (u32, Instant)>>,
}

impl Guard {
    pub(crate) fn locked(&self, address: IpAddr) -> bool {
        let all = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        all.get(&network(address))
            .is_some_and(|(n, at)| *n >= MAX_FAILURES && at.elapsed() < WINDOW)
    }

    pub(crate) fn failed(&self, address: IpAddr) {
        let mut all = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        let address = network(address);
        all.retain(|_, (_, at)| at.elapsed() < WINDOW);
        if all.len() >= MAX_ADDRESSES && !all.contains_key(&address) {
            let oldest = all.iter().min_by_key(|(_, (_, at))| *at).map(|(a, _)| *a);
            if let Some(a) = oldest {
                all.remove(&a);
            }
        }
        let entry = all.entry(address).or_insert_with(|| (0, Instant::now()));
        *entry = (entry.0.saturating_add(1), Instant::now());
    }
}

/// Compares without stopping at the first difference, so that the time does
/// not tell how much of a password was right. The length is not hidden.
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use std::net::Ipv6Addr;

    use super::*;

    #[tokio::test]
    async fn the_addresses_of_one_ipv6_64_are_locked_together() {
        let guard = Guard::default();
        let host = |net: u16, n: u16| IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, net, 0, 0, 0, n));
        for n in 0..5 {
            guard.failed(host(0, n));
        }
        assert!(guard.locked(host(0, 100)));
        assert!(!guard.locked(host(1, 0)));
    }
}
