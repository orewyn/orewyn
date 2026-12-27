//! How a file that does not parse is told. The line at fault can hold a secret, so it is
//! never quoted and no value is repeated (CWE-209, CWE-532,
//! [security](../../../docs/design/security.md#identity-and-encryption)).

use std::ops::Range;

/// What is wrong with `text`, by line and column. `toml`'s own `Display` quotes the line, so
/// every TOML file that can hold a secret is told through this.
#[must_use]
pub fn told(message: &str, span: Option<Range<usize>>, text: &str) -> String {
    let message = without_value(message);
    let Some(span) = span else {
        return message;
    };
    let bytes = text.as_bytes();
    let before = bytes.get(..span.start).unwrap_or(bytes);
    let mut lines = before.split(|&b| b == b'\n');
    let start = lines.next_back().unwrap_or_default();
    let line = lines.count() + 1;
    let column = String::from_utf8_lossy(start).chars().count() + 1;
    format!("line {line}, column {column}: {message}")
}

/// [`told`] for an error of `toml`. One without a span names its key instead of a line.
#[must_use]
pub fn told_de(error: &toml::de::Error, text: &str) -> String {
    let mut out = told(error.message(), error.span(), text);
    if error.span().is_none()
        && let Some(key) = error.to_string().lines().rfind(|l| l.starts_with("in `"))
    {
        out = format!("{out} {key}");
    }
    out
}

/// `serde` repeats the value that it refuses; this keeps its kind and what was expected.
fn without_value(message: &str) -> String {
    let heads = ["invalid type: ", "invalid value: ", "unknown variant "];
    let Some(head) = heads.into_iter().find(|h| message.starts_with(h)) else {
        return message.to_owned();
    };
    // The last one: the value itself can hold the same words.
    let (got, expected) = message
        .get(head.len()..)
        .unwrap_or_default()
        .rsplit_once(", expected ")
        .unwrap_or_default();
    let kind = match head {
        "unknown variant " => "",
        _ => got.split(['`', '"']).next().unwrap_or_default().trim_end(),
    };
    match kind {
        "" => format!("{}, expected {expected}", head.trim_end_matches([':', ' '])),
        _ => format!("{head}{kind}, expected {expected}"),
    }
}
