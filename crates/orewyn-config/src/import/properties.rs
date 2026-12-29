//! Java's properties format, as `server.properties` uses it.

use std::collections::BTreeMap;

/// The pairs of the file; a later line wins, as in Java.
pub(super) fn parse(text: &str) -> BTreeMap<String, String> {
    lines(text).iter().map(|line| pair(line)).collect()
}

/// The lines that hold a pair. A line that ends in an odd number of backslashes
/// goes on in the next one, so that no half of a value is read as a name.
fn lines(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    let mut open = String::new();
    for line in text.lines().map(str::trim_start) {
        if open.is_empty() && (line.is_empty() || line.starts_with(['#', '!'])) {
            continue;
        }
        let slashes = line.len() - line.trim_end_matches('\\').len();
        if slashes % 2 == 1 {
            open.push_str(line.strip_suffix('\\').unwrap_or(line));
        } else {
            open.push_str(line);
            all.push(std::mem::take(&mut open));
        }
    }
    if !open.is_empty() {
        all.push(open);
    }
    all
}

/// Splits a line at its first `=`, `:` or space that no backslash escapes.
fn pair(line: &str) -> (String, String) {
    let mut key = String::new();
    let mut chars = line.chars();
    let mut ended = ' ';
    while let Some(c) = chars.next() {
        match c {
            '=' | ':' | ' ' | '\t' | '\u{c}' => {
                ended = c;
                break;
            }
            '\\' => key.extend(escaped(&mut chars)),
            c => key.push(c),
        }
    }
    let mut rest = chars.as_str().trim_start();
    // After spaces, one `=` or `:` still belongs to the separator.
    if !matches!(ended, '=' | ':') {
        rest = rest.strip_prefix(['=', ':']).unwrap_or(rest).trim_start();
    }
    let mut value = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => value.extend(escaped(&mut chars)),
            c => value.push(c),
        }
    }
    (key, value)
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
