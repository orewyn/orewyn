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
    web && !before_fragment.is_empty()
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

/// An authority is not empty when nothing follows it, and `[` stands only in it or in
/// the query.
fn host_and_path(rest: &str) -> bool {
    let (hierarchy, _query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = match hierarchy.strip_prefix("//") {
        Some("") => return false,
        Some(rest) => rest
            .find('/')
            .and_then(|at| rest.get(at..))
            .unwrap_or_default(),
        None => hierarchy,
    };
    !path.contains(['[', ']'])
}
