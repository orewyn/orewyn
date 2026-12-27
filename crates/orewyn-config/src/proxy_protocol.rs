//! The `proxy-protocol-trusted` key: the load balancers whose PROXY protocol
//! header names the client
//! ([ADR-0337](../../../docs/adr/ADR-0337-proxy-protocol-from-trusted-addresses.md)).

use std::net::IpAddr;

use crate::config::settings::{ConfigError, value};

const KEY: &str = "proxy-protocol-trusted";

/// Each entry is an address or a network, `10.0.0.0/8`, as `(base, prefix)`.
pub(crate) fn settings(entries: &[String]) -> Result<Vec<(IpAddr, u8)>, ConfigError> {
    entries.iter().map(|e| network(e)).collect()
}

fn network(entry: &str) -> Result<(IpAddr, u8), ConfigError> {
    let bad = || {
        value(
            KEY,
            format!("{entry:?} is not an address or address/prefix"),
        )
    };
    let (address, prefix) = match entry.split_once('/') {
        Some((address, prefix)) => (address, Some(prefix)),
        None => (entry, None),
    };
    let address: IpAddr = address.parse().map_err(|_| bad())?;
    let width = if address.is_ipv4() { 32 } else { 128 };
    let prefix = match prefix {
        Some(text) => text.parse().ok().filter(|p| *p <= width).ok_or_else(bad)?,
        None => width,
    };
    Ok((address, prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_an_address_or_a_network() {
        let one = |e: &str| network(e).map(|(a, p)| (a.to_string(), p)).ok();
        assert_eq!(one("10.0.0.5"), Some(("10.0.0.5".to_owned(), 32)));
        assert_eq!(one("fd00::/8"), Some(("fd00::".to_owned(), 8)));
        for bad in [
            "balancer.local",
            "10.0.0.0/33",
            "fd00::/129",
            "10.0.0.0/",
            "/8",
        ] {
            assert_eq!(one(bad), None, "{bad}");
        }
    }
}
