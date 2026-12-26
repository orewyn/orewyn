use super::{install, pin_links, warn_if_stale};
use std::fs;
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("cargo-orewyn-skills-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn checkout(root: &Path, text: &str) {
    for name in ["orewyn-game-logic", "orewyn-skills-maintain"] {
        let dir = root.join("skills").join(name);
        fs::create_dir_all(dir.join("examples/x")).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            format!("{text} [g](../../docs/guides/a.md)\n"),
        )
        .unwrap();
        fs::write(dir.join("sources.toml"), "sources = []\n").unwrap();
    }
}

#[test]
fn install_pins_links_skips_maintain_and_examples() {
    let (src, dst) = (scratch("src"), scratch("dst"));
    checkout(&src, "one");
    let changed = install(&src, &dst, "abc123").unwrap();
    assert_eq!(changed, ["orewyn-game-logic"]);
    let text = fs::read_to_string(dst.join("skills/orewyn-game-logic/SKILL.md")).unwrap();
    assert!(text.contains("](https://github.com/orewyn/orewyn/blob/abc123/docs/guides/a.md)"));
    assert!(!dst.join("skills/orewyn-skills-maintain").exists());
    assert!(!dst.join("skills/orewyn-game-logic/examples").exists());
    assert!(!dst.join("skills/orewyn-game-logic/sources.toml").exists());
    for dir in [".claude/skills", ".agent/skills"] {
        let link = dst.join(dir).join("orewyn-game-logic");
        assert!(link.join("SKILL.md").exists(), "{dir} link works");
    }
    assert_eq!(
        fs::read_to_string(dst.join("skills/.orewyn-rev")).unwrap(),
        "abc123\n"
    );
}

#[test]
fn update_changes_orewyn_skills_and_leaves_own_skill_alone() {
    let (src, dst) = (scratch("usrc"), scratch("udst"));
    checkout(&src, "one");
    install(&src, &dst, "r1").unwrap();
    let own = dst.join("skills/my-skill");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("SKILL.md"), "mine").unwrap();
    assert!(install(&src, &dst, "r1").unwrap().is_empty());
    checkout(&src, "two");
    assert_eq!(install(&src, &dst, "r2").unwrap(), ["orewyn-game-logic"]);
    assert_eq!(fs::read_to_string(own.join("SKILL.md")).unwrap(), "mine");
    assert_eq!(
        fs::read_to_string(dst.join("skills/.orewyn-rev")).unwrap(),
        "r2\n"
    );
}

#[test]
fn pin_links_rewrites_only_doc_links() {
    let out = pin_links("[a](../docs/x.md) [b](other.md) [c](../../docs/y.md)", "r");
    assert!(out.contains("blob/r/docs/x.md") && out.contains("blob/r/docs/y.md"));
    assert!(out.contains("(other.md)"));
}

#[test]
fn stale_check_is_silent_without_an_installed_rev() {
    // No skills/.orewyn-rev and no SDK dependency: nothing to warn about, and no panic.
    warn_if_stale(&scratch("stale"));
}
