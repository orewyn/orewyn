//! Cutting a text of vanilla's command syntax at the marks outside its brackets and quotes.

use alloc::vec::Vec;

/// The parts of `text` between the `mark`s that are outside brackets and quotes.
pub(super) fn split(text: &str, mark: char) -> Vec<&str> {
    let (mut parts, mut from) = (Vec::new(), 0);
    let (mut depth, mut quote, mut escaped) = (0usize, None, false);
    for (at, c) in text.char_indices() {
        if let Some(open) = quote {
            if !escaped && c == open {
                quote = None;
            }
            escaped = !escaped && c == '\\';
            continue;
        }
        match c {
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            '"' | '\'' => quote = Some(c),
            _ if c == mark && depth == 0 => {
                parts.push(&text[from..at]);
                from = at + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[from..]);
    parts
}

/// `head` and what its brackets hold, for `head[inside]`. `inside` is `None` without brackets.
/// The result is `None` when the brackets do not close at the end.
pub(super) fn bracketed(text: &str, open: char, close: char) -> Option<(&str, Option<&str>)> {
    match text.split_once(open) {
        None => Some((text, None)),
        Some((head, rest)) => Some((head, Some(rest.strip_suffix(close)?))),
    }
}

/// An ID with its namespace, `minecraft:` where the text has none.
pub(super) fn namespaced(id: &str) -> alloc::string::String {
    if id.contains(':') {
        id.into()
    } else {
        alloc::format!("minecraft:{id}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_inside_brackets_and_quotes_do_not_cut() {
        let parts = split("a={x:1,y:[2,3]},b=\"c,d\",e='\\',f'", ',');
        assert_eq!(parts, ["a={x:1,y:[2,3]}", "b=\"c,d\"", "e='\\',f'"]);
        assert_eq!(bracketed("stone", '[', ']'), Some(("stone", None)));
        assert_eq!(bracketed("s[a=1]", '[', ']'), Some(("s", Some("a=1"))));
        assert_eq!(bracketed("s[a=1", '[', ']'), None);
    }
}
