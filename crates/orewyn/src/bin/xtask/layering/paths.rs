//! The module paths that a source file names.

/// Every path that `text` names under `crate::` or `super::`, from the crate
/// root. `at` is the module path of the file. Comments and the unit tests at the
/// end of the file are left out.
///
/// ponytail: the scan reads text, so it does not follow a path that a macro
/// builds. Upgrade path: resolve paths with `syn` if one ever hides a rule.
pub(super) fn used_paths(text: &str, at: &[String]) -> Vec<Vec<String>> {
    let code = text.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
    let code: String = without_strings(code)
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut out = Vec::new();
    for (start, _) in code.match_indices("crate::") {
        if starts_a_path(&code, start) {
            expand(&code[start + "crate::".len()..], &[], &mut out);
        }
    }
    for (start, _) in code.match_indices("super::") {
        if !starts_a_path(&code, start) {
            continue;
        }
        let mut rest = &code[start..];
        let mut up = 0;
        while let Some(shorter) = rest.strip_prefix("super::") {
            rest = shorter;
            up += 1;
        }
        expand(rest, &at[..at.len().saturating_sub(up)], &mut out);
    }
    out
}

/// `code` without what its string literals hold: a generator writes paths that
/// its own module does not use.
fn without_strings(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let (mut inside, mut last) = (false, ' ');
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if inside => {
                chars.next();
            }
            // The quote of the character literal `'"'` opens nothing.
            '"' if !(last == '\'' && chars.peek() == Some(&'\'')) => inside = !inside,
            _ if !inside => out.push(c),
            '\n' => out.push(c),
            _ => {}
        }
        last = c;
    }
    out
}

/// Whether the text at `start` is not the tail of a longer name or path.
fn starts_a_path(code: &str, start: usize) -> bool {
    !code[..start]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == ':')
}

/// Reads the path or `{..}` group that `rest` starts with, below `prefix`.
fn expand(rest: &str, prefix: &[String], out: &mut Vec<Vec<String>>) {
    let mut path = prefix.to_vec();
    let mut rest = rest.trim_start();
    loop {
        if let Some(group) = rest.strip_prefix('{') {
            for item in items(group) {
                expand(item, &path, out);
            }
            return;
        }
        let end = rest
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        if end == 0 {
            break;
        }
        path.push(rest[..end].to_owned());
        match rest[end..].strip_prefix("::") {
            Some(next) => rest = next,
            None => break,
        }
    }
    out.push(path);
}

/// The parts of a `{..}` group, split at its own commas.
fn items(group: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut from) = (0_u32, 0);
    for (i, c) in group.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth > 0 => depth -= 1,
            '}' => {
                out.push(&group[from..i]);
                break;
            }
            ',' if depth == 0 => {
                out.push(&group[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.retain(|item| !item.trim().is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::used_paths;

    fn joined(text: &str, at: &[&str]) -> Vec<String> {
        let at: Vec<String> = at.iter().map(|s| (*s).to_owned()).collect();
        used_paths(text, &at)
            .iter()
            .map(|path| path.join("::"))
            .collect()
    }

    #[test]
    fn groups_are_expanded() {
        let text = "use crate::{net::{auth, link}, model};\ncrate::plugin::Report;";
        assert_eq!(
            joined(text, &[]),
            ["net::auth", "net::link", "model", "plugin::Report"]
        );
    }

    #[test]
    fn super_counts_from_the_file() {
        let text = "use super::super::light::Grid;";
        assert_eq!(joined(text, &["vanilla", "blocks"]), ["light::Grid"]);
    }

    #[test]
    fn a_path_in_a_string_is_not_used() {
        assert!(joined("let a = \"use crate::kernel;\\\" crate::edge\";", &[]).is_empty());
        assert_eq!(joined("let q = '\"'; crate::model::X;", &[]), ["model::X"]);
    }

    #[test]
    fn comments_and_longer_names_are_not_paths() {
        assert!(joined("// crate::a\nmycrate::auth::x", &[]).is_empty());
    }
}
