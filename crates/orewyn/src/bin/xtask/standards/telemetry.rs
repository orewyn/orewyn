//! Every field of a log line or a span is in the attribute registry
//! ([telemetry](../../../../../../docs/design/telemetry.md)). A bare name such
//! as `world` would be a second name for something that has one.

use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result};
use orewyn::telemetry::{attributes, spans};
use proc_macro2::{Delimiter, TokenStream, TokenTree};

use crate::workspace::Member;

/// Fields that `tracing-opentelemetry` reads and does not export.
const READ_BY_THE_SDK: [&str; 3] = ["otel.kind", "otel.name", "otel.status_code"];

/// The macros of `tracing` that take fields.
const MACROS: [&str; 11] = [
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "event",
    "span",
    "debug_span",
    "info_span",
    "warn_span",
    "error_span",
];

pub fn check(root: &Path, members: &[Member], problems: &mut Vec<String>) -> Result<()> {
    for member in members {
        scan(root, &root.join(&member.dir).join("src"), problems)?;
    }
    Ok(())
}

fn scan(root: &Path, dir: &Path, problems: &mut Vec<String>) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            scan(root, &path, problems)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            let source = fs::read_to_string(&path)?;
            // Reading the tokens of every file takes seconds, looking for the word does not.
            if !source.contains("tracing::") {
                continue;
            }
            let file = path.strip_prefix(root).unwrap_or(&path).display();
            let names = unknown(&source).with_context(|| format!("reading {file}"))?;
            problems.extend(names.into_iter().map(|name| {
                format!(
                    "{file}: the span, or the field of a log line or span, `{name}` is not in the \
                     registry (crates/orewyn/src/telemetry)"
                )
            }));
        }
    }
    Ok(())
}

/// The spans of `source`, and the fields of its `tracing` macros, that the registry lacks.
fn unknown(source: &str) -> Result<Vec<String>> {
    let tokens: TokenStream = source
        .parse()
        .map_err(|e| anyhow::anyhow!("not Rust: {e}"))?;
    let mut names = Vec::new();
    walk(tokens, &mut names);
    names.retain(|name| match name.strip_prefix('"') {
        Some(span) => spans::find(span.trim_end_matches('"')).is_none(),
        None => attributes::find(name).is_none() && !READ_BY_THE_SDK.contains(&name.as_str()),
    });
    Ok(names)
}

fn walk(tokens: TokenStream, names: &mut Vec<String>) {
    let mut before: [Option<String>; 2] = [None, None];
    for token in tokens {
        if let TokenTree::Group(group) = &token {
            let [name, bang] = &before;
            let is_macro = bang.as_deref() == Some("!")
                && name.as_deref().is_some_and(|n| MACROS.contains(&n));
            if is_macro && group.delimiter() != Delimiter::Bracket {
                let span = name.as_deref().is_some_and(|n| n.ends_with("span"));
                fields(group.stream(), span, names);
            }
            walk(group.stream(), names);
        }
        let [_, last] = before;
        before = [last, Some(token.to_string())];
    }
}

/// The names before the message of an event or after the name of a span:
/// `a.b = value`, `%a` or `a`.
fn fields(tokens: TokenStream, span: bool, names: &mut Vec<String>) {
    let mut part = Vec::new();
    for token in tokens {
        if matches!(&token, TokenTree::Punct(p) if p.as_char() == ',') {
            names.extend(field(&part));
            part.clear();
        } else if !span && part.is_empty() && matches!(token, TokenTree::Literal(_)) {
            // The message; what follows are its arguments.
            return;
        } else if let (true, TokenTree::Group(braced)) = (part.is_empty(), &token) {
            // `target: "t", { a.b = value }, "message"`.
            fields(braced.stream(), true, names);
        } else {
            part.push(token);
        }
    }
    names.extend(field(&part));
}

fn field(part: &[TokenTree]) -> Option<String> {
    let mut name = String::new();
    // The name of a span, which keeps its quotes.
    if let [TokenTree::Literal(span)] = part {
        return Some(span.to_string());
    }
    for token in part {
        match token {
            TokenTree::Punct(p) if name.is_empty() && matches!(p.as_char(), '%' | '?') => {}
            TokenTree::Punct(p) if p.as_char() == '.' => name.push('.'),
            // `target: "x"` is a setting and `Level::INFO` a level.
            TokenTree::Punct(p) if p.as_char() == ':' => return None,
            TokenTree::Ident(i) => name.push_str(&i.to_string()),
            _ => break,
        }
    }
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_outside_the_registry_is_found() {
        let source = r#"
            fn f() {
                tracing::warn!(target: "t", %world, user.id = %id, player = 1, "a, b = {c}", c = 2);
                let s = tracing::info_span!(parent: None, "minecraft.x", otel.kind = "client", plugin);
                match x { Err(e) => error!(exception.message = %e.to_string(), "no") }
                tracing::debug!(target: "t", { user.name, region = 1 }, "yes");
                tracing::info!("only {a}", a = 1);
            }
        "#;
        assert_eq!(
            unknown(source).unwrap(),
            ["world", "player", "\"minecraft.x\"", "plugin", "region"]
        );
    }
}
