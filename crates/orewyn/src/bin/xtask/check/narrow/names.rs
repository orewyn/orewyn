//! What a Rust file names, read from its text: the modules it declares, what it
//! imports, and every path in it.
//!
//! ponytail: the scan does not know a macro's body from code, nor a string from a
//! path, so it finds too much rather than too little. Upgrade path: `syn`, once
//! that selects tests that no change can break.

use std::collections::BTreeSet;

pub(super) type Path = Vec<String>;

/// One name that a `use` brings in. The name of a glob is `*`.
pub(super) struct Import {
    pub(super) path: Path,
    pub(super) name: String,
}

#[derive(Default)]
pub(super) struct Names {
    /// The modules that `mod x;` declares.
    pub(super) children: BTreeSet<String>,
    /// Whether it has a module in its own text, where `super` is the file.
    pub(super) nested: bool,
    pub(super) imports: Vec<Import>,
    /// Every path of two or more names, the imported ones too.
    pub(super) paths: BTreeSet<Path>,
    /// The types and traits that an `impl` names and the file does not define.
    pub(super) foreign: BTreeSet<Path>,
    /// Whether it defines a macro, which other files use without a path.
    pub(super) macros: bool,
}

/// Reads `text`, whose comment lines name nothing.
pub(super) fn read(text: &str) -> Names {
    let code: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let code = code.join("\n");
    let tokens = tokens(&code);
    let mut names = Names::default();
    let mut defined = BTreeSet::new();
    let mut implemented = Vec::new();
    for (at, &token) in tokens.iter().enumerate() {
        let rest = &tokens[at + 1..];
        match (token, rest) {
            ("mod", [name, ";", ..]) => {
                names.children.insert((*name).to_owned());
            }
            ("mod", [_, "{", ..]) => names.nested = true,
            ("macro_rules", _) => names.macros = true,
            ("use", _) => import(rest, &[], &mut names.imports),
            ("struct" | "enum" | "trait" | "type" | "union", [name, ..]) => {
                defined.insert((*name).to_owned());
            }
            ("impl", _) => implemented.extend(header(rest)),
            _ => {}
        }
        let inside = at > 0 && tokens[at - 1] == "::";
        if !inside && is_word(token) && rest.first() == Some(&"::") {
            names.paths.insert(path(&tokens[at..]).0);
        }
    }
    let imported = names.imports.iter().map(|import| import.path.clone());
    names.paths.extend(imported);
    implemented.retain(|path| path.len() > 1 || !defined.contains(&path[0]));
    names.foreign = implemented.into_iter().collect();
    names
}

fn is_word(token: &str) -> bool {
    token.starts_with(|c: char| c.is_alphabetic() || c == '_')
}

/// Words, `::`, and every other character that is not a space on its own.
fn tokens(code: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = code.trim_start();
    while let Some(first) = rest.chars().next() {
        let word = rest
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        let length = match word {
            0 if rest.starts_with("::") => 2,
            0 => first.len_utf8(),
            _ => word,
        };
        out.push(&rest[..length]);
        rest = rest[length..].trim_start();
    }
    out
}

/// The path that `tokens` start with, and how many tokens it takes.
fn path(tokens: &[&str]) -> (Path, usize) {
    let mut path = Vec::new();
    let mut at = 0;
    while let Some(word) = tokens.get(at).filter(|token| is_word(token)) {
        path.push((*word).to_owned());
        if tokens.get(at + 1) != Some(&"::") {
            return (path, at + 1);
        }
        at += 2;
    }
    (path, at)
}

/// Reads one tree of a `use`, below `prefix`.
fn import(tokens: &[&str], prefix: &[String], out: &mut Vec<Import>) {
    let (inner, length) = path(tokens);
    let mut path = [prefix, &inner].concat();
    let rest = &tokens[length..];
    match rest {
        ["{", group @ ..] => {
            for item in items(group) {
                import(item, &path, out);
            }
        }
        ["*", ..] => out.push(Import {
            path,
            name: "*".to_owned(),
        }),
        _ => {
            if path.len() > 1 && path.last().is_some_and(|last| last == "self") {
                path.pop();
            }
            let renamed = match rest {
                ["as", name, ..] => Some((*name).to_owned()),
                _ => path.last().cloned(),
            };
            out.extend(renamed.map(|name| Import { path, name }));
        }
    }
}

/// The parts of a `{..}` group after its opening brace, split at its own commas.
fn items<'a>(group: &'a [&'a str]) -> Vec<&'a [&'a str]> {
    let mut out = Vec::new();
    let (mut depth, mut from) = (0_u32, 0);
    for (at, &token) in group.iter().enumerate() {
        match token {
            "{" => depth += 1,
            "}" if depth > 0 => depth -= 1,
            "}" | "," if depth == 0 => {
                out.push(&group[from..at]);
                from = at + 1;
                if token == "}" {
                    break;
                }
            }
            _ => {}
        }
    }
    out.retain(|item| !item.is_empty());
    out
}

/// The trait and the type of an `impl`, up to its body.
fn header(tokens: &[&str]) -> Vec<Path> {
    let mut out = Vec::new();
    let (mut depth, mut at) = (0_u32, 0);
    while let Some(&token) = tokens.get(at) {
        let mut step = 1;
        match token {
            "{" | ";" | "where" => break,
            "<" => depth += 1,
            ">" => depth = depth.saturating_sub(1),
            "for" | "dyn" | "mut" => {}
            _ if depth == 0 && is_word(token) => {
                let (path, length) = path(&tokens[at..]);
                out.push(path);
                step = length;
            }
            _ => {}
        }
        at += step;
    }
    out
}
