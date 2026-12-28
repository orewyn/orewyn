//! The drift check must fail on each kind of drift, with a message that names the fix.

use std::fs;
use std::path::PathBuf;

use super::skill::{Skill, front_matter};
use super::{code, coverage, drift, glob, layout, names};
use crate::workspace_root;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("orewyn-skills-test-{}-{tag}", std::process::id()));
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
    "---\nname: orewyn-demo\ndescription: Use it.\n---\nPreview: this API can still change.\n";

#[test]
fn a_name_that_differs_from_the_folder_and_a_long_description_fail() {
    let root = temp("front");
    let bad = GOOD.replace("name: orewyn-demo", "name: orewyn-other");
    let long = GOOD.replace("Use it.", &"x".repeat(1100));
    for (text, want) in [
        (bad.as_str(), "is not the folder name"),
        (long.as_str(), "at most 1024"),
    ] {
        let skill = skill_in(&root, "orewyn-demo", text);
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
    let skill = skill_in(&root, "orewyn-demo", GOOD);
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
        std::os::unix::fs::symlink("/abs/path", claude.join("orewyn-demo")).unwrap_or_default();
        std::os::unix::fs::symlink("../../skills/orewyn-demo", claude.join("stray"))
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
        "orewyn-demo",
        &format!(
            "{GOOD}\nRun `cargo orewyn build --turbo` and see [x](missing.md) and `acme:nope/api`.\n"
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
fn a_changed_source_fails_until_the_skill_folder_changes() {
    let root = temp("drift");
    let skill = skill_in(&root, "orewyn-demo", GOOD);
    fs::write(root.join("src.txt"), "one").unwrap_or_default();
    fs::write(skill.dir.join("sources.toml"), "sources = [\"src.txt\"]\n").unwrap_or_default();
    let git = |args: &[&str]| {
        let done = std::process::Command::new("git")
            .current_dir(&root)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false", "-c", "core.hooksPath=none"])
            .args(args)
            .output();
        assert!(done.is_ok_and(|o| o.status.success()), "git {args:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "base"]);
    git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let problems = || {
        let changes = drift::Changes::since_main(&root).unwrap_or_else(|e| panic!("{e}"));
        let mut problems = Vec::new();
        drift::check(&root, &skill, changes.as_ref(), &mut problems);
        problems
    };
    assert!(problems().is_empty(), "{:?}", problems());

    fs::write(root.join("src.txt"), "two").unwrap_or_default();
    let found = problems();
    assert!(
        found
            .iter()
            .any(|p| p.contains("src.txt") && p.contains("--accept orewyn-demo")),
        "{found:?}"
    );

    let changes = drift::Changes::since_main(&root)
        .ok()
        .flatten()
        .unwrap_or_else(|| panic!("no origin/main"));
    drift::accept(&root, &skill, &changes, "a/branch").unwrap_or_else(|e| panic!("{e}"));
    assert!(problems().is_empty(), "{:?}", problems());
    assert!(skill.dir.join("reviews/a-branch").exists());
}

#[test]
fn front_matter_and_globs_read_what_they_should() {
    assert_eq!(
        front_matter(GOOD).map(|f| f.0),
        Some("orewyn-demo".to_owned())
    );
    let root = temp("glob");
    fs::create_dir_all(root.join("a/b")).unwrap_or_default();
    fs::write(root.join("a/b/c.rs"), "").unwrap_or_default();
    fs::write(root.join("a/d.md"), "").unwrap_or_default();
    assert_eq!(glob::expand(&root, "a/**"), ["a/b/c.rs", "a/d.md"]);
    assert_eq!(glob::expand(&root, "a/*.md"), ["a/d.md"]);
}

/// Check 3 on one skill against the real SDK, in a work folder of its own.
fn compile_problems(tag: &str, body: &str) -> Vec<String> {
    let dir = temp(tag);
    let skill = skill_in(&dir, "orewyn-demo", &format!("{GOOD}\n{body}\n"));
    let root = workspace_root();
    let work = root.join(format!("target/skills-check-{tag}"));
    let known = names::Known::read(&root);
    let mut problems = Vec::new();
    code::check(&root, &work, &[skill], &known, &mut problems).unwrap_or_else(|e| panic!("{e}"));
    problems
}

/// Regression test: checks in different folders shared one package name, so a check could take
/// the build of another for its own and pass.
#[test]
fn checks_in_different_folders_do_not_share_a_build() {
    let target = workspace_root().join("target");
    let one = code::package_name(&target.join("skills-check-path"));
    let two = code::package_name(&target.join("skills-check-key"));
    assert_ne!(one, two);
}

#[test]
fn work_folders_that_share_a_target_build_different_packages() {
    let name = |folder: &str| code::package_name(&workspace_root().join("target").join(folder));
    assert_ne!(name("skills-check-path"), name("skills-check-key"));
}

#[test]
fn an_orewyn_path_that_does_not_exist_fails() {
    let problems = compile_problems("path", "Use `orewyn::no_such_thing`.");
    assert!(
        problems
            .iter()
            .any(|p| p.contains("skills/orewyn-demo/SKILL.md:7")
                && p.contains("no_such_thing")
                && p.contains("fix the name")),
        "{problems:?}"
    );
}

#[test]
fn a_manifest_block_with_an_unknown_key_fails() {
    let block = "```toml manifest\n[[plugin]]\nid = \"acme:demo\"\nversion = \"0.1.0\"\n\
                 colour = \"red\"\n```";
    let problems = compile_problems("key", block);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("does not parse") && p.contains("colour")),
        "{problems:?}"
    );
}

#[test]
fn a_new_public_sdk_module_that_no_skill_names_fails_until_one_does() {
    let root = temp("cover");
    let src = root.join("crates/orewyn-sdk/src");
    fs::create_dir_all(&src).unwrap_or_default();
    let lib = fs::read_to_string(workspace_root().join("crates/orewyn-sdk/src/lib.rs"))
        .unwrap_or_else(|e| panic!("{e}"));
    fs::write(src.join("lib.rs"), format!("{lib}\npub mod brand_new;\n")).unwrap_or_default();
    for (text, reported) in [("", true), ("See `orewyn::brand_new`.\n", false)] {
        let skill = skill_in(&root, "orewyn-demo", &format!("{GOOD}{text}"));
        let mut problems = Vec::new();
        coverage::check(&root, &[skill], &[], &mut problems);
        assert_eq!(
            problems
                .iter()
                .any(|p| p.contains("SDK module `brand_new` is in no skill")),
            reported,
            "{problems:?}"
        );
    }
}
