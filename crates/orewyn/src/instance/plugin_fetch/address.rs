//! Which URL a plugin may reach, and at which addresses.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use reqwest::Url;

use crate::config::Hosts;

/// A URL that the config allows, with the addresses of its host.
pub(super) struct Target {
    pub(super) host: String,
    pub(super) addresses: Vec<SocketAddr>,
}

/// Checks `url` against the lists and resolves its host. The request must go to
/// these addresses, so that a name cannot change between the check and the use.
pub(super) async fn check(hosts: &Hosts, url: &Url) -> Result<Target, String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only `http` and `https` URLs are sent".to_owned());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("a URL must hold no user or password; send a header".to_owned());
    }
    let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
        return Err("the URL has no host".to_owned());
    };
    let with_port = format!("{host}:{port}");
    // A bare entry is the port of the scheme only.
    let lists = |l: &std::collections::BTreeSet<String>| {
        l.contains(&with_port) || (url.port().is_none() && l.contains(host))
    };
    let private = lists(&hosts.private);
    if !private && !lists(&hosts.public) {
        return Err(format!(
            "`{with_port}` is not a host that the config lists for this plugin"
        ));
    }
    let name = host.trim_start_matches('[').trim_end_matches(']');
    let addresses: Vec<SocketAddr> = tokio::net::lookup_host((name, port))
        .await
        .map_err(|_| format!("`{host}` was not found"))?
        .collect();
    if addresses.is_empty() {
        return Err(format!("`{host}` was not found"));
    }
    if !private && !addresses.iter().all(|a| is_public(a.ip())) {
        return Err(format!(
            "`{host}` has a private address; list it in `permissions.private-hosts`"
        ));
    }
    Ok(Target {
        host: host.to_owned(),
        addresses,
    })
}

fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(a) => is_public_v4(a),
        IpAddr::V6(a) => a
            .to_ipv4_mapped()
            .map_or_else(|| is_public_v6(a), is_public_v4),
    }
}

fn is_public_v4(a: Ipv4Addr) -> bool {
    let [first, second, third, _] = a.octets();
    let reserved = first == 0
        || first >= 240
        // Shared address space of providers.
        || (first == 100 && (64..128).contains(&second))
        // Protocol assignments and benchmarking.
        || (first == 192 && second == 0 && third == 0)
        || (first == 198 && (18..20).contains(&second));
    !(reserved
        || a.is_private()
        || a.is_loopback()
        || a.is_link_local()
        || a.is_multicast()
        || a.is_documentation())
}

/// Global unicast, `2000::/3`, without the ranges in it that reach elsewhere: the
/// protocol assignments `2001::/23` (Teredo), documentation and 6to4.
fn is_public_v6(a: Ipv6Addr) -> bool {
    let [first, second, ..] = a.segments();
    (first & 0xe000) == 0x2000
        && !(first == 0x2001 && (second < 0x0200 || second == 0x0db8))
        && first != 0x2002
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_of_the_open_internet_are_public() {
        for yes in [
            "1.1.1.1",
            "93.184.216.34",
            "2606:4700::1111",
            "::ffff:8.8.8.8",
        ] {
            assert!(yes.parse().is_ok_and(is_public), "{yes}");
        }
        for no in [
            "0.0.0.0",
            "10.0.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.1.1",
            "198.18.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "64:ff9b::7f00:1",
            "2001::1",
            "2002:7f00:1::",
            "fc00::1",
            "fe80::1",
            "ff02::1",
        ] {
            assert!(!no.parse().is_ok_and(is_public), "{no}");
        }
    }

    #[tokio::test]
    async fn a_url_needs_a_listed_host_and_port() {
        let hosts = Hosts {
            public: ["1.1.1.1".to_owned(), "127.0.0.1:81".to_owned()].into(),
            private: ["[::1]:8080".to_owned()].into(),
        };
        let ask = async |url: &str| match Url::parse(url) {
            Ok(url) => check(&hosts, &url).await.map(|_| ()),
            Err(e) => Err(e.to_string()),
        };
        assert_eq!(ask("https://1.1.1.1/a").await, Ok(()));
        assert_eq!(ask("http://[::1]:8080/").await, Ok(()));
        for (url, why) in [
            ("https://1.1.1.1:8443/", "is not a host"),
            ("https://8.8.8.8/", "is not a host"),
            ("http://127.0.0.1:81/", "private address"),
            ("ftp://1.1.1.1/", "only `http`"),
            ("https://a:b@1.1.1.1/", "no user or password"),
        ] {
            assert!(ask(url).await.is_err_and(|e| e.contains(why)), "{url}");
        }
    }
}
