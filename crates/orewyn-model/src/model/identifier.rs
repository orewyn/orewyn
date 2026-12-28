//! The rule for a `namespace:path` name.

/// Whether a text is a `namespace:path` of the game.
#[must_use]
pub fn is_identifier(name: &str) -> bool {
    let fits = |part: &str, more: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || more.contains(c))
    };
    name.split_once(':')
        .is_some_and(|(n, p)| fits(n, "_.-") && fits(p, "_.-/"))
}

/// The identifier with `minecraft` as the namespace when it names none.
#[must_use]
pub fn full_id(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}
