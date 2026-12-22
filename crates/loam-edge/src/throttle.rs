//! A limit on logins for each address over time
//! ([ADR 0152](../../../docs/adr/0152-security-standards-and-their-guard-rails.md)).
//!
//! The connection limit bounds how many connections an address has open,
//! not how often it opens one. Each login costs a key exchange and a
//! request to the session service, whose patience with one instance is
//! limited, so an address gets a budget of logins: a token bucket that
//! holds one minute of them. A server list ping is not a login.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

/// The most addresses that are remembered. Over it, addresses whose budget
/// is full again are forgotten; if none is, a new address is not limited,
/// so the table never grows without a bound.
const MAX_ADDRESSES: usize = 16_384;

/// Milliseconds in the minute that the budget covers.
const MINUTE_MS: u64 = 60_000;

/// What is left of one address's budget.
#[derive(Debug, Clone, Copy)]
struct Bucket {
    /// Logins left, in units of one login per `MINUTE_MS`.
    left: u64,
    /// When `left` was last refilled.
    refilled: Instant,
}

/// The login budgets of every address that logged in lately.
#[derive(Debug)]
pub(crate) struct LoginThrottle {
    per_minute: u64,
    buckets: Mutex<BTreeMap<u128, Bucket>>,
}

/// One key for each IPv4 address and for each IPv6 `/64`: a single
/// customer usually holds a whole `/64`.
fn key(address: IpAddr) -> u128 {
    match address {
        IpAddr::V4(v4) => u128::from(v4.to_ipv6_mapped()),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => u128::from(v4.to_ipv6_mapped()),
            None => u128::from(v6) & !u128::from(u64::MAX),
        },
    }
}

impl LoginThrottle {
    /// A throttle that lets each address log in `per_minute` times a minute.
    pub(crate) fn new(per_minute: u32) -> Self {
        Self {
            per_minute: u64::from(per_minute),
            buckets: Mutex::default(),
        }
    }

    /// Counts one login of `address` at `now`. Returns `false` when the
    /// address is over its budget.
    pub(crate) fn allow(&self, address: IpAddr, now: Instant) -> bool {
        let full = self.per_minute.saturating_mul(MINUTE_MS);
        let mut buckets = self.buckets.lock().unwrap_or_else(PoisonError::into_inner);
        let key = key(address);
        if !buckets.contains_key(&key) && buckets.len() >= MAX_ADDRESSES {
            let rate = self.per_minute;
            buckets.retain(|_, b| refill(*b, rate, full, now).left < full);
            if buckets.len() >= MAX_ADDRESSES {
                return true;
            }
        }
        let bucket = buckets.entry(key).or_insert(Bucket {
            left: full,
            refilled: now,
        });
        *bucket = refill(*bucket, self.per_minute, full, now);
        match bucket.left.checked_sub(MINUTE_MS) {
            Some(left) => {
                bucket.left = left;
                true
            }
            None => false,
        }
    }
}

/// The bucket at `now`: each millisecond gives back `rate` units, up to `full`.
fn refill(bucket: Bucket, rate: u64, full: u64, now: Instant) -> Bucket {
    let elapsed = now.saturating_duration_since(bucket.refilled);
    let millis = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
    if millis == 0 {
        return bucket;
    }
    Bucket {
        left: bucket
            .left
            .saturating_add(millis.saturating_mul(rate))
            .min(full),
        refilled: now,
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::time::Duration;

    use super::*;

    fn v4(last: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(203, 0, 113, last))
    }

    #[test]
    fn an_address_gets_its_minute_of_logins_and_then_waits() {
        let throttle = LoginThrottle::new(3);
        let start = Instant::now();
        assert!((0..3).all(|_| throttle.allow(v4(1), start)));
        assert!(!throttle.allow(v4(1), start));
        // Another address has its own budget.
        assert!(throttle.allow(v4(2), start));
        // Three a minute is one every 20 seconds.
        assert!(!throttle.allow(v4(1), start + Duration::from_secs(19)));
        assert!(throttle.allow(v4(1), start + Duration::from_secs(21)));
    }

    #[test]
    fn one_ipv6_customer_has_one_budget() {
        let throttle = LoginThrottle::new(1);
        let start = Instant::now();
        let host = |n: u16| IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 1, 2, 0, 0, 0, n));
        assert!(throttle.allow(host(1), start));
        assert!(!throttle.allow(host(2), start));
        let other = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 1, 3, 0, 0, 0, 1));
        assert!(throttle.allow(other, start));
        // An IPv4 address is the same address when it arrives mapped.
        assert!(throttle.allow(v4(9), start));
        let mapped = IpAddr::V6(Ipv4Addr::new(203, 0, 113, 9).to_ipv6_mapped());
        assert!(!throttle.allow(mapped, start));
    }

    #[test]
    fn the_table_has_a_bound() {
        let throttle = LoginThrottle::new(1);
        let start = Instant::now();
        for n in 0..u32::try_from(MAX_ADDRESSES).unwrap() + 100 {
            throttle.allow(IpAddr::V4(Ipv4Addr::from(n)), start);
        }
        let len = |t: &LoginThrottle| t.buckets.lock().unwrap().len();
        assert_eq!(len(&throttle), MAX_ADDRESSES);
        // After a minute every budget is full again, so the old entries go.
        throttle.allow(v4(1), start + Duration::from_secs(61));
        assert_eq!(len(&throttle), 1);
    }
}
