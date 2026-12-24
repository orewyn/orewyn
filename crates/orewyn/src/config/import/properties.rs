//! Java's properties format, as `server.properties` uses it.

use std::collections::BTreeMap;

/// The pairs of the file; a later line wins, as in Java.
pub(super) fn parse(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .map(str::trim_start)
        .filter(|l| !l.is_empty() && !l.starts_with(['#', '!']))
        .map(pair)
        .collect()
}

/// Splits a line at its first `=` or `:` that no backslash escapes.
// ponytail: no line continuations; vanilla writes one line for each property.
fn pair(line: &str) -> (String, String) {
    let mut key = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '=' | ':' => break,
            '\\' => key.extend(escaped(&mut chars)),
            c => key.push(c),
        }
    }
    let mut value = String::new();
    let mut chars = chars.as_str().trim_start().chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => value.extend(escaped(&mut chars)),
            c => value.push(c),
        }
    }
    (key.trim_end().to_owned(), value)
}

/// The character after a backslash.
fn escaped(chars: &mut std::str::Chars<'_>) -> Option<char> {
    Some(match chars.next()? {
        't' => '\t',
        'n' => '\n',
        'r' => '\r',
        'f' => '\u{c}',
        'u' => unicode(chars)?,
        other => other,
    })
}

/// `\uXXXX`, and the second half of a pair for characters above U+FFFF.
fn unicode(chars: &mut std::str::Chars<'_>) -> Option<char> {
    let high = hex(chars)?;
    if !(0xD800..0xDC00).contains(&high) {
        return char::from_u32(high);
    }
    (chars.next()? == '\\' && chars.next()? == 'u').then_some(())?;
    let low = hex(chars)?.checked_sub(0xDC00)?;
    char::from_u32(0x1_0000 + ((high - 0xD800) << 10) + low)
}

fn hex(chars: &mut std::str::Chars<'_>) -> Option<u32> {
    let digits: String = chars.take(4).collect();
    u32::from_str_radix(&digits, 16).ok()
}
