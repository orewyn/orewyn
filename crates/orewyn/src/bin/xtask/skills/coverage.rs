//! Check 4: every public module of `orewyn-sdk`, item of the harness prelude, top-level manifest
//! key, `cargo orewyn` command, template and SDK guide is named in at least one skill.

use std::fs;
use std::path::Path;

use super::skill::Skill;

/// An SDK module that a plugin author never imports by name.
const HIDDEN_MODULES: [&str; 3] = ["world", "rt", "manifest"];

#[allow(
    clippy::too_many_lines,
    reason = "one linear pass with a short block for each kind of name"
)]
pub fn check(root: &Path, skills: &[Skill], commands: &[String], problems: &mut Vec<String>) {
    let all: String = skills
        .iter()
        .map(Skill::text)
        .collect::<Vec<_>>()
        .join("\n");
    let uncovered = fs::read_to_string(root.join("skills/uncovered.toml")).unwrap_or_default();
    let named = |word: &str| all.contains(word) || uncovered.contains(&format!("\"{word}\""));
    let mut need = |kind: &str, word: &str, how: &str, spelled: &[String]| {
        if !spelled.iter().any(|s| named(s)) {
            problems.push(format!(
                "coverage: the {kind} `{word}` is in no skill; {how}, or list it in skills/uncovered.toml with the reason"
            ));
        }
    };
    let read = |p: &str| fs::read_to_string(root.join(p)).unwrap_or_default();
    for module in lines_after(&read("crates/orewyn-sdk/src/lib.rs"), "pub mod ", ';') {
        if !HIDDEN_MODULES.contains(&module.as_str())
            && module != "prelude"
            && module != "__private"
        {
            need(
                "SDK module",
                &module,
                "teach it in the skill that fits (`orewyn-skills-maintain` says which)",
                &[format!("orewyn::{module}"), format!("`{module}`")],
            );
        }
    }
    let test_lib = read("crates/orewyn/src/tools/harness/mod.rs");
    let prelude = test_lib.split("pub mod prelude").nth(1).unwrap_or_default();
    for item in prelude.split(['{', '}', ',', ';']).filter(|w| {
        w.trim().chars().all(|c| c.is_alphanumeric() || c == '_')
            && !w.trim().is_empty()
            && w.trim().chars().next().is_some_and(char::is_uppercase)
    }) {
        let item = item.trim();
        need(
            "test harness item",
            item,
            "teach it in `orewyn-testing`",
            &[item.to_owned()],
        );
    }
    let manifest_rs = read("crates/orewyn-contracts/src/manifest.rs");
    let raw = manifest_rs.split("struct Raw {").nth(1).unwrap_or_default();
    let raw = raw.split("\n}").next().unwrap_or_default();
    let mut rename = None;
    for line in raw.lines().map(str::trim) {
        if let Some(r) = line.strip_prefix("#[serde(") {
            rename = r
                .split("rename = \"")
                .nth(1)
                .and_then(|r| r.split('"').next())
                .map(String::from);
        } else if let Some((key, _)) = line
            .split_once(':')
            .filter(|_| !line.starts_with("//") && !line.starts_with('#'))
        {
            let key = rename.take().unwrap_or_else(|| key.to_owned());
            need(
                "manifest key",
                &key,
                "teach it in the skill that fits",
                &[
                    format!("`{key}`"),
                    format!("[{key}"),
                    format!("{key} ="),
                    format!("[plugin.{key}"),
                    format!("[[plugin]]\n{key}"),
                ],
            );
        }
    }
    for command in commands {
        need(
            "`cargo orewyn` command",
            command,
            "teach it in `orewyn-plugin-start` or `orewyn-testing`",
            &[format!("cargo orewyn {command}")],
        );
    }
    for dir in sorted_dirs(&root.join("templates"))
        .into_iter()
        .filter(|d| d != "tests")
    {
        need(
            "template",
            &dir,
            "name it in `orewyn-plugin-start`",
            &[format!("`{dir}`"), format!("--template {dir}")],
        );
    }
    for guide in sorted_files(&root.join("docs/guides/sdk")) {
        need(
            "SDK guide",
            &guide,
            "link it from the skill that teaches the topic",
            &[format!("guides/sdk/{guide}"), format!("]({guide}")],
        );
    }
}

fn lines_after(text: &str, prefix: &str, end: char) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.strip_prefix(prefix))
        .filter_map(|l| l.strip_suffix(end))
        .map(String::from)
        .collect()
}

fn sorted_dirs(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

fn sorted_files(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "md"))
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}
