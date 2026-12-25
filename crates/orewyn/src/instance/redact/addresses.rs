//! Finding IP addresses in free text.

use std::net::{Ipv4Addr, Ipv6Addr};

use super::ADDRESS;
use crate::model::{IpBanEdit, ListCall};

/// Replaces parts of each run of `member` characters that `find` names.
pub(super) fn scrub(
    input: &str,
    member: impl Fn(char) -> bool,
    find: impl Fn(&str, &str, &str) -> Option<(usize, usize)>,
) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find(&member) {
        let (before, tail) = rest.split_at(start);
        out.push_str(before);
        let end = tail.find(|c: char| !member(c)).unwrap_or(tail.len());
        let (run, after) = tail.split_at(end);
        match find(&out, run, after).and_then(|(a, b)| Some((run.get(..a)?, run.get(b..)?))) {
            Some((head, foot)) => {
                out.push_str(head);
                out.push_str(ADDRESS);
                out.push_str(foot);
            }
            None => out.push_str(run),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The span of an IPv4 address in a run of digits and dots.
pub(super) fn v4(_before: &str, run: &str, _after: &str) -> Option<(usize, usize)> {
    let trimmed = run.trim_matches('.');
    let ip: Ipv4Addr = trimmed.parse().ok()?;
    let start = run.len() - run.trim_start_matches('.').len();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some((start, start + trimmed.len()))
}

/// The span of an IPv6 address in a run of hex digits, colons and dots. A run
/// inside a word is a path such as `net::add`, not an address.
pub(super) fn v6(before: &str, run: &str, after: &str) -> Option<(usize, usize)> {
    let mut start = 0;
    let mut end = run.len();
    if run.starts_with(':') && !run.starts_with("::") {
        start += 1;
    }
    while run.get(start..end)?.ends_with('.')
        || (run.get(start..end)?.ends_with(':') && !run.get(start..end)?.ends_with("::"))
    {
        end -= 1;
    }
    let ip: Ipv6Addr = run.get(start..end)?.parse().ok()?;
    let word = |c: char| c.is_alphanumeric() || c == '_';
    if ends_in_word(before) || after.chars().next().is_some_and(word) {
        return None;
    }
    let mapped_local = ip
        .to_ipv4_mapped()
        .is_some_and(|v| v.is_loopback() || v.is_unspecified());
    (!ip.is_loopback() && !ip.is_unspecified() && !mapped_local).then_some((start, end))
}

/// Whether the text ends in a letter or digit that is not the end of an ANSI
/// colour code such as `ESC[0m`.
fn ends_in_word(before: &str) -> bool {
    let colour = before.strip_suffix('m').is_some_and(|b| {
        b.trim_end_matches(|c: char| c.is_ascii_digit() || c == ';')
            .ends_with("\u{1b}[")
    });
    !colour
        && before
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// An address of a ban that a client sent, in place of which a replay reads
/// the unspecified one.
pub(super) fn anonymise_bans(call: &mut ListCall<IpBanEdit, String>) {
    let unknown = Ipv4Addr::UNSPECIFIED.to_string();
    match call {
        ListCall::Set(bans) | ListCall::Add(bans) => bans
            .iter_mut()
            .filter_map(|b| b.ip.as_mut())
            .for_each(|ip| ip.clone_from(&unknown)),
        ListCall::Remove(ips) => ips.iter_mut().for_each(|ip| ip.clone_from(&unknown)),
        ListCall::Get | ListCall::Clear => {}
    }
}
