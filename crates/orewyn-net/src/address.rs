//! Which addresses count as one peer for a limit.

use std::net::IpAddr;

/// Whether `address` is in the network of `base` and its first `prefix` bits.
/// An IPv4 address that arrives mapped into IPv6 is its IPv4 address.
#[must_use]
pub fn within(address: IpAddr, (base, prefix): (IpAddr, u8)) -> bool {
    let bits = |ip: IpAddr| match ip {
        IpAddr::V4(v4) => (32, u128::from(u32::from(v4))),
        IpAddr::V6(v6) => (128, u128::from(v6)),
    };
    let ((width, address), (base_width, base)) = (bits(address.to_canonical()), bits(base));
    let host = width - u32::from(prefix).min(width);
    width == base_width && (address ^ base).checked_shr(host).unwrap_or(0) == 0
}

/// The network that a per-address limit counts `address` under: one IPv4
/// address, also when it arrives mapped into IPv6, or one IPv6 `/64`, which a
/// single customer usually holds whole.
#[must_use]
pub fn network(address: IpAddr) -> u128 {
    match address.to_canonical() {
        IpAddr::V4(v4) => u128::from(v4.to_ipv6_mapped()),
        IpAddr::V6(v6) => u128::from(v6) & !u128::from(u64::MAX),
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, Ipv6Addr};

    use super::*;

    #[test]
    fn an_address_is_within_the_networks_that_share_its_prefix() {
        let ip = |text: &str| text.parse::<IpAddr>().unwrap();
        assert!(within(ip("10.1.2.3"), (ip("10.0.0.0"), 8)));
        assert!(!within(ip("11.1.2.3"), (ip("10.0.0.0"), 8)));
        assert!(within(ip("::ffff:10.1.2.3"), (ip("10.1.2.3"), 32)));
        assert!(!within(ip("10.1.2.4"), (ip("10.1.2.3"), 32)));
        assert!(within(ip("203.0.113.9"), (ip("0.0.0.0"), 0)));
        assert!(!within(ip("2001:db8::1"), (ip("0.0.0.0"), 0)));
        assert!(within(ip("fd00::9"), (ip("fd00::"), 8)));
    }

    #[test]
    fn a_slash_64_is_one_network_and_a_mapped_address_is_its_ipv4() {
        let v6 = |net, host| IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 1, net, 0, 0, 0, host));
        assert_eq!(network(v6(2, 1)), network(v6(2, 2)));
        assert_ne!(network(v6(2, 1)), network(v6(3, 1)));
        let v4 = Ipv4Addr::new(203, 0, 113, 9);
        assert_eq!(network(v4.into()), network(v4.to_ipv6_mapped().into()));
        assert_ne!(
            network(v4.into()),
            network(Ipv4Addr::new(203, 0, 113, 8).into())
        );
    }
}
