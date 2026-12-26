//! Check 2: every name in the text exists. `orewyn::` paths, helper attributes, `cargo orewyn`
//! commands and flags, event and contract IDs, relative links.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::skill::Skill;

/// What the repository knows, read from its own sources.
pub struct Known {
    pub attributes: BTreeSet<String>,
    pub commands: BTreeSet<String>,
    pub flags: BTreeSet<String>,
    pub ids: BTreeSet<String>,
}

impl Known {
    pub fn read(root: &Path) -> Self {
        let read = |p: &str| fs::read_to_string(root.join(p)).unwrap_or_default();
        let handlers = read("crates/orewyn-macros/src/handlers.rs");
        let mut attributes: BTreeSet<String> = ["on", "react", "on_world", "interact"]
            .map(String::from)
            .into();
        for list in ["const PLAIN", "const BLOCKS"] {
            let names = handlers.split(list).nth(1).unwrap_or_default();
            attributes.extend(quoted(names.split("];").next().unwrap_or_default()));
        }
        let lib = read("crates/orewyn-macros/src/lib.rs");
        for pair in lib.split("pub fn ").skip(1) {
            attributes.extend(pair.split('(').next().map(String::from));
        }
        let main = read("crates/orewyn/src/bin/cargo-orewyn/main.rs");
        let usage = main.split("const USAGE").nth(1).unwrap_or_default();
        let usage = usage.split("\";").next().unwrap_or_default();
        let mut commands = BTreeSet::new();
        let mut flags = BTreeSet::new();
        for line in usage.lines().skip(1).filter(|l| l.starts_with("  ")) {
            commands.extend(line.split_whitespace().next().map(String::from));
            for w in line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
                if w.starts_with("--") {
                    flags.insert(w.to_owned());
                }
            }
        }
        let mut ids: BTreeSet<String> = orewyn::plugin::host_events()
            .iter()
            .map(|e| e.id.clone())
            .collect();
        ids.extend(wit_contracts(&root.join("wit")));
        Self {
            attributes,
            commands,
            flags,
            ids,
        }
    }
}

fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(String::from)
        .collect()
}

/// `namespace:package/interface` for each interface of each package in `wit/`.
fn wit_contracts(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(wit_contracts(&path));
        } else if path.extension().is_some_and(|e| e == "wit") {
            out.extend(interfaces(&fs::read_to_string(&path).unwrap_or_default()));
        }
    }
    out
}

/// The contracts of one WIT text.
pub fn interfaces(text: &str) -> Vec<String> {
    let package = text
        .lines()
        .find_map(|l| l.strip_prefix("package "))
        .map(|p| {
            p.split('@')
                .next()
                .unwrap_or_default()
                .trim_end_matches(';')
                .to_owned()
        })
        .unwrap_or_default();
    text.lines()
        .filter_map(|l| l.strip_prefix("interface "))
        .map(|i| format!("{package}/{}", i.trim_end_matches('{').trim()))
        .collect()
}

/// The `orewyn::` paths in a line, without the macro bang.
pub fn orewyn_paths(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(at) = rest.find("orewyn::") {
        let before = rest[..at].chars().last();
        let tail = &rest[at..];
        let end = tail
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'))
            .unwrap_or(tail.len());
        let path = tail[..end].trim_end_matches(':');
        // `orewyn::tools::harness::` and `my_orewyn::` are other names.
        if !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            out.push(path.to_owned());
        }
        rest = &tail[end..];
    }
    out
}

pub fn check(
    root: &Path,
    skill: &Skill,
    known: &Known,
    own_ids: &BTreeSet<String>,
    problems: &mut Vec<String>,
) {
    for (file, text) in &skill.docs {
        let at = |n: usize| format!("skills/{}/{file}:{n}", skill.name);
        for (i, line) in text.lines().enumerate() {
            let n = i + 1;
            cargo_orewyn(line, &at(n), known, problems);
            for token in id_tokens(line) {
                if !known.ids.contains(&token)
                    && !own_ids.contains(&token)
                    && !PLACEHOLDERS.contains(&token.as_str())
                {
                    problems.push(format!(
                        "{}: `{token}` is not an event or contract ID of wit/ or of this skill's examples; fix the ID or add the example that defines it",
                        at(n)
                    ));
                }
            }
            for link in links(line) {
                let target = link.split('#').next().unwrap_or_default();
                let base = skill
                    .dir
                    .join(Path::new(file).parent().unwrap_or_else(|| Path::new("")));
                if !target.is_empty() && !base.join(target).exists() && !root.join(target).exists()
                {
                    problems.push(format!(
                        "{}: the link `{link}` does not resolve; fix the path",
                        at(n)
                    ));
                }
            }
        }
    }
}

/// Placeholders that the skills use in prose.
const PLACEHOLDERS: [&str; 3] = [
    "vendor:pkg/iface",
    "vendor:name/api",
    "namespace:package/interface",
];

fn cargo_orewyn(line: &str, at: &str, known: &Known, problems: &mut Vec<String>) {
    let Some(rest) = line
        .find("cargo orewyn ")
        .map(|i| &line[i + "cargo orewyn ".len()..])
    else {
        return;
    };
    let mut words = rest.split_whitespace();
    let Some(command) = words.next() else { return };
    let command = command.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-');
    if command.starts_with(['<', '[', '(']) || command.is_empty() {
        return;
    }
    if !known.commands.contains(command) {
        problems.push(format!(
            "{at}: `cargo orewyn {command}` is not a command; the commands are: {}",
            known
                .commands
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    for w in words.filter(|w| w.starts_with("--")) {
        let flag = w.trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '-'));
        if !known.flags.contains(flag) {
            problems.push(format!("{at}: `cargo orewyn {command}` has no flag `{flag}`; see `crates/orewyn/src/bin/cargo-orewyn/main.rs`"));
        }
    }
}

/// `vendor:name/path` tokens in backticks or code: contract and event IDs.
fn id_tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in line
        .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '/' | '_' | '.')))
    {
        let word = word.trim_matches(['.', ':', '/']);
        let Some((ns, rest)) = word.split_once(':') else {
            continue;
        };
        let name_ok = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        };
        if let Some((pkg, iface)) = rest.split_once('/')
            && name_ok(ns)
            && name_ok(pkg)
            && name_ok(iface)
            && !["http", "https", "file"].contains(&ns)
            && ns != "host"
        {
            out.push(word.to_owned());
        }
    }
    out
}

fn links(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(i) = rest.find("](") {
        let tail = &rest[i + 2..];
        let end = tail.find(')').unwrap_or(tail.len());
        let target = &tail[..end];
        if !target.is_empty() && !target.starts_with(['#', '/']) && !target.contains("://") {
            out.push(target.to_owned());
        }
        rest = &tail[end..];
    }
    out
}
