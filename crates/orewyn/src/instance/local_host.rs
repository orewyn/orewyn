//! The `Host` check of the HTTP listeners on localhost. A web page that points
//! its own name at 127.0.0.1 (DNS rebinding) keeps that name in `Host`.

use std::net::IpAddr;

/// Whether a `Host` header names this machine.
pub(super) fn is_local(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    name.eq_ignore_ascii_case("localhost")
        || name.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::is_local;

    #[test]
    fn only_this_machine_is_a_local_host() {
        for yes in ["localhost", "LocalHost:8765", "127.0.0.1:1", "[::1]:8765"] {
            assert!(is_local(yes), "{yes}");
        }
        for no in ["evil.example", "127.0.0.1.evil.example", "10.0.0.1", ""] {
            assert!(!is_local(no), "{no}");
        }
    }
}
