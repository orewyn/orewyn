//! The keys that a plugin adds to a TOML file of its folder.

use crate::toml_error::told;

/// The most bytes of a key that a plugin adds.
const MAX_KEY: usize = 256;
/// The most parts of such a key.
const MAX_PARTS: usize = 16;

/// `text` with `value`, written as TOML, at the dotted `key` when nothing is
/// there, under `comment`; `None` when the key is set. Everything that the
/// admin wrote stays, comments included.
///
/// # Errors
///
/// Fails when the text or the value is not TOML, the key is not one, or a part
/// of it is set to something that is not a table.
pub fn add_key(
    text: &str,
    key: &str,
    value: &str,
    comment: &str,
) -> Result<Option<String>, String> {
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| told(e.message(), e.span(), text))?;
    let value: toml_edit::Value = value.trim().parse().map_err(|e: toml_edit::TomlError| {
        let why = told(e.message(), e.span(), value.trim());
        format!("the value of `{key}` is not TOML: {why}")
    })?;
    let parts: Vec<&str> = key.split('.').collect();
    let Some((last, tables)) = parts.split_last() else {
        return Err("an empty key".to_owned());
    };
    // A table for each part, written one inside another: a long key would
    // overflow the stack and write a header for each part.
    if key.len() > MAX_KEY || parts.len() > MAX_PARTS || parts.iter().any(|p| p.is_empty()) {
        return Err(format!(
            "a key is at most {MAX_PARTS} parts joined by `.`, {MAX_KEY} bytes in all"
        ));
    }
    let mut table: &mut dyn toml_edit::TableLike = doc.as_table_mut();
    for part in tables {
        table = table
            .entry(part)
            .or_insert_with(|| toml_edit::Item::Table(toml_edit::Table::new()))
            .as_table_like_mut()
            .ok_or_else(|| format!("`{part}` of `{key}` is not a table"))?;
    }
    if table.contains_key(last) {
        return Ok(None);
    }
    table.insert(last, toml_edit::Item::Value(value));
    // An inline table holds no comments.
    let decor = table.key_mut(last);
    if let (Some(mut name), false) = (decor, comment.is_empty()) {
        let mut lines = String::new();
        for line in comment.lines() {
            let line = line.replace(|c: char| c.is_control(), " ");
            lines.extend(["# ", &line, "\n"]);
        }
        name.leaf_decor_mut().set_prefix(lines);
    }
    Ok(Some(doc.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_added_once_and_the_comments_stay() {
        let text = "# mine\nspeed = 2 # fast\n";
        let added = add_key(text, "arena.size", "8", "Players in an arena.");
        assert_eq!(
            added,
            Ok(Some(
                "# mine\nspeed = 2 # fast\n\n[arena]\n# Players in an arena.\nsize = 8\n"
                    .to_owned()
            ))
        );
        assert_eq!(add_key(text, "speed", "9", ""), Ok(None));
        assert!(add_key(text, "speed.x", "9", "").is_err());
        assert!(add_key(text, &"a.".repeat(100), "1", "").is_err());
        assert!(add_key(text, "a", "not toml", "").is_err());
    }
}
