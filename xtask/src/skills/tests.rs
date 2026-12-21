//! The drift check must fail on each kind of drift, with a message that names the fix.

use std::fs;
use std::path::PathBuf;

use super::skill::{Skill, front_matter};
use super::{fingerprint, glob, layout, names};

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("loam-skills-test-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_default();
    dir
}

fn skill_in(root: &std::path::Path, name: &str, text: &str) -> Skill {
    let dir = root.join("skills").join(name);
    fs::create_dir_all(&dir).unwrap_or_default();
    fs::write(dir.join("SKILL.md"), text).unwrap_or_default();
    fs::write(dir.join("sources.toml"), "sources = []\n").unwrap_or_default();
    Skill::load(&dir).unwrap_or_else(|e| panic!("{e}"))
}

const GOOD: &str =
    "---\nname: loam-demo\ndescription: Use it.\n---\nPreview: this API changes before 0.7.3.\n";

#[test]
fn a_name_that_differs_from_the_folder_and_a_long_description_fail() {
    let root = temp("front");
    let bad = GOOD.replace("name: loam-demo", "name: loam-other");
    let long = GOOD.replace("Use it.", &"x".repeat(1100));
    for (text, want) in [
        (bad.as_str(), "is not the folder name"),
        (long.as_str(), "at most 1024"),
    ] {
        let skill = skill_in(&root, "loam-demo", text);
        let mut problems = Vec::new();
        layout::check(&root, &[skill], &mut problems);
        assert!(
            problems.iter().any(|p| p.contains(want)),
            "{want}: {problems:?}"
        );
    }
}

#[test]
fn a_missing_dangling_wrong_and_extra_symlink_each_fail() {
    let root = temp("links");
    let skill = skill_in(&root, "loam-demo", GOOD);
    let claude = root.join(".claude/skills");
    fs::create_dir_all(&claude).unwrap_or_default();
    let mut problems = Vec::new();
    layout::check(&root, std::slice::from_ref(&skill), &mut problems);
    assert!(
        problems.iter().any(|p| p.contains("missing symlink")),
        "{problems:?}"
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/abs/path", claude.join("loam-demo")).unwrap_or_default();
        std::os::unix::fs::symlink("../../skills/loam-demo", claude.join("stray"))
            .unwrap_or_default();
        let mut problems = Vec::new();
        layout::check(&root, std::slice::from_ref(&skill), &mut problems);
        assert!(
            problems.iter().any(|p| p.contains("relative link")),
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("stray") && p.contains("remove it")),
            "{problems:?}"
        );
    }
}

#[test]
fn a_flag_that_does_not_exist_and_a_link_that_does_not_resolve_fail() {
    let root = temp("names");
    let skill = skill_in(
        &root,
        "loam-demo",
        &format!(
            "{GOOD}\nRun `cargo loam build --turbo` and see [x](missing.md) and `acme:nope/api`.\n"
        ),
    );
    let known = names::Known {
        attributes: std::collections::BTreeSet::new(),
        commands: ["build".to_owned()].into(),
        flags: ["--release".to_owned()].into(),
        ids: std::collections::BTreeSet::new(),
    };
    let mut problems = Vec::new();
    names::check(
        &root,
        &skill,
        &known,
        &std::collections::BTreeSet::new(),
        &mut problems,
    );
    for want in ["no flag `--turbo`", "does not resolve", "acme:nope/api"] {
        assert!(
            problems.iter().any(|p| p.contains(want)),
            "{want}: {problems:?}"
        );
    }
}

#[test]
fn a_changed_source_fails_until_accepted() {
    let root = temp("print");
    let skill = skill_in(&root, "loam-demo", GOOD);
    fs::write(root.join("src.txt"), "one").unwrap_or_default();
    fs::write(skill.dir.join("sources.toml"), "sources = [\"src.txt\"]\n").unwrap_or_default();
    fingerprint::accept(&root, &skill).unwrap_or_else(|e| panic!("{e}"));
    let mut problems = Vec::new();
    fingerprint::check(&root, &skill, &mut problems);
    assert!(problems.is_empty(), "{problems:?}");
    fs::write(root.join("src.txt"), "two").unwrap_or_default();
    fingerprint::check(&root, &skill, &mut problems);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("src.txt") && p.contains("--accept loam-demo")),
        "{problems:?}"
    );
    fingerprint::accept(&root, &skill).unwrap_or_else(|e| panic!("{e}"));
    let mut again = Vec::new();
    fingerprint::check(&root, &skill, &mut again);
    assert!(again.is_empty(), "{again:?}");
}

#[test]
fn front_matter_and_globs_read_what_they_should() {
    assert_eq!(
        front_matter(GOOD).map(|f| f.0),
        Some("loam-demo".to_owned())
    );
    let root = temp("glob");
    fs::create_dir_all(root.join("a/b")).unwrap_or_default();
    fs::write(root.join("a/b/c.rs"), "").unwrap_or_default();
    fs::write(root.join("a/d.md"), "").unwrap_or_default();
    assert_eq!(glob::expand(&root, "a/**"), ["a/b/c.rs", "a/d.md"]);
    assert_eq!(glob::expand(&root, "a/*.md"), ["a/d.md"]);
}
