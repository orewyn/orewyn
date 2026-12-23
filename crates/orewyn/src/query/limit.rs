//! How often one address may ask. A fixed table, so that forged addresses cost no memory.

use std::hash::{BuildHasher as _, RandomState};
use std::net::IpAddr;

/// Datagrams of one address that are read in one second.
pub(super) const PER_SECOND: u8 = 20;
/// Counters; two addresses in one share a budget.
const SLOTS: usize = 4096;

pub(super) struct Limit {
    hasher: RandomState,
    second: u64,
    used: Box<[u8; SLOTS]>,
}

impl Limit {
    pub(super) fn new() -> Self {
        Self {
            hasher: RandomState::new(),
            second: 0,
            used: Box::new([0; SLOTS]),
        }
    }

    /// Counts one datagram of `address` in `second`. `false` when it is over its budget.
    pub(super) fn allow(&mut self, address: IpAddr, second: u64) -> bool {
        if second != self.second {
            self.second = second;
            self.used.fill(0);
        }
        // An IPv6 customer usually holds a whole `/64`.
        let network = match address.to_canonical() {
            IpAddr::V4(v4) => u128::from(v4.to_ipv6_mapped()),
            IpAddr::V6(v6) => u128::from(v6) & !u128::from(u64::MAX),
        };
        let slot = usize::try_from(self.hasher.hash_one(network) % SLOTS as u64);
        let Some(used) = slot.ok().and_then(|s| self.used.get_mut(s)) else {
            return false;
        };
        if *used >= PER_SECOND {
            return false;
        }
        *used += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_has_a_budget_each_second_and_a_slash_64_shares_it() {
        let mut limit = Limit::new();
        let a: IpAddr = [0x2001, 0xdb8, 0, 0, 0, 0, 0, 1].into();
        let same_network: IpAddr = [0x2001, 0xdb8, 0, 0, 0, 0, 0, 2].into();
        for _ in 0..PER_SECOND {
            assert!(limit.allow(a, 1));
        }
        assert!(!limit.allow(a, 1));
        assert!(!limit.allow(same_network, 1));
        assert!(limit.allow(a, 2));
    }
}
