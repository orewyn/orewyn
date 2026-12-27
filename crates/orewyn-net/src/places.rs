//! Places on a listener, limited in total and for each address, so that one
//! peer cannot take the places of the others.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};

use crate::net::address::network;

/// The places that are taken.
#[derive(Default)]
struct Held {
    total: usize,
    /// Only networks that hold a place, so there are never more than `total`.
    by_network: BTreeMap<u128, usize>,
}

/// The places of one listener.
pub struct Places {
    total: usize,
    per_address: usize,
    held: Mutex<Held>,
}

/// One place, given back when it is dropped.
pub struct Place {
    places: Arc<Places>,
    network: u128,
}

impl Places {
    /// `total` places, of which one network holds at most `per_address`.
    #[must_use]
    pub fn new(total: usize, per_address: usize) -> Arc<Self> {
        Arc::new(Self {
            total,
            per_address,
            held: Mutex::default(),
        })
    }

    /// A place for `address`, or `None` when all places or its share are taken.
    pub fn take(self: &Arc<Self>, address: IpAddr) -> Option<Place> {
        let network = network(address);
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let of_network = held.by_network.get(&network).copied().unwrap_or(0);
        if held.total >= self.total || of_network >= self.per_address {
            return None;
        }
        held.total += 1;
        held.by_network.insert(network, of_network + 1);
        Some(Place {
            places: Arc::clone(self),
            network,
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let held = &self.places.held;
        let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
        held.total = held.total.saturating_sub(1);
        if let Some(n) = held.by_network.get_mut(&self.network) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                held.by_network.remove(&self.network);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv6Addr;

    use super::*;

    #[test]
    fn a_network_has_its_share_and_all_have_the_total() {
        let places = Places::new(3, 2);
        let host = |net, n| IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, net, 0, 0, 0, n));
        let first = places.take(host(1, 1));
        let second = places.take(host(1, 2));
        assert!(first.is_some() && second.is_some());
        // The share of a `/64`, whichever of its addresses asks.
        assert!(places.take(host(1, 3)).is_none());
        let other = places.take(host(2, 1));
        assert!(other.is_some());
        assert!(places.take(host(3, 1)).is_none(), "over the total");
        drop(first);
        assert!(places.take(host(1, 3)).is_some(), "given back");
        drop((second, other));
        let held = places.held.lock().unwrap();
        assert_eq!((held.total, held.by_network.len()), (0, 0));
    }
}
