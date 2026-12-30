//! A key added to a TOML file; `toml_edit` keeps the comments.

use super::{Added, comment_lines};
use crate::toml_error::told;

pub(super) fn add(text: &str, added: Added<'_>) -> Result<Option<String>, String> {
    let Added {
        key,
        parts,
        value,
        comment,
    } = added;
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| told(e.message(), e.span(), text))?;
    let Some((last, tables)) = parts.split_last() else {
        return Err("an empty key".to_owned());
    };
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
        for line in comment_lines(comment) {
            lines.extend(["# ", &line, "\n"]);
        }
        name.leaf_decor_mut().set_prefix(lines);
    }
    Ok(Some(doc.to_string()))
}
