//! Cutting a text of vanilla's command syntax at its brackets.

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
    fn brackets_close_at_the_end() {
        assert_eq!(bracketed("stone", '[', ']'), Some(("stone", None)));
        assert_eq!(bracketed("s[a=1]", '[', ']'), Some(("s", Some("a=1"))));
        assert_eq!(bracketed("s[a=1", '[', ']'), None);
    }
}
