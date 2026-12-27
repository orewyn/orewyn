//! The addresses that vanilla opens: an `http` or `https` URI that Java parses.

use crate::protocol::Nbt;

use super::super::super::super::registries::Registries;

pub(super) fn web(nbt: &Nbt, _: &Registries) -> bool {
    nbt.as_str().is_some_and(parses)
}

fn parses(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    let web = scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https");
    let (before_fragment, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    // `https:` and `https://` alone are no address; `https://?q` is one.
    web && !(before_fragment.is_empty() || rest == "//")
        && !fragment.contains('#')
        && legal(rest)
        && host_and_path(before_fragment)
}

/// No space, control or reserved character, and every `%` starts an escape.
fn legal(rest: &str) -> bool {
    let reserved = |c: char| c.is_control() || c.is_whitespace() || "\"<>\\^`{|}".contains(c);
    let escaped = |after: &str| {
        let mut digits = after.bytes().take(2);
        digits.len() == 2 && digits.all(|b| b.is_ascii_hexdigit())
    };
    !rest.chars().any(reserved) && rest.split('%').skip(1).all(escaped)
}

/// `[` and `]` stand around an IPv6 host, in the query, or in an address without `/`.
fn host_and_path(rest: &str) -> bool {
    let (hierarchy, _query) = rest.split_once('?').unwrap_or((rest, ""));
    let brackets = ['[', ']'];
    match hierarchy.strip_prefix("//") {
        Some(rest) => {
            let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
            !path.contains(brackets) && (!authority.contains(brackets) || ipv6(authority))
        }
        None => !hierarchy.starts_with('/') || !hierarchy.contains(brackets),
    }
}

/// `[address]`, with a user before it and a port after it or without.
fn ipv6(authority: &str) -> bool {
    let host = authority.split_once('@').map_or(authority, |(user, host)| {
        if user.contains(['[', ']']) { "" } else { host }
    });
    let split = host.strip_prefix('[').and_then(|h| h.split_once(']'));
    split.is_some_and(|(address, port)| {
        let address = address.split_once('%').map_or(address, |(a, _)| a);
        let port = port.is_empty()
            || port
                .strip_prefix(':')
                .is_some_and(|p| p.bytes().all(|b| b.is_ascii_digit()));
        address.parse::<std::net::Ipv6Addr>().is_ok() && port
    })
}
