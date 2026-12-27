//! `cargo orewyn new` with each template of `templates/`, and with `--no-skills`.
#![allow(clippy::unwrap_used, reason = "a test fails by panicking")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

/// Every template folder, so that a new one is covered without a change here.
fn templates() -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(checkout().join("templates"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != "tests")
        .collect();
    out.sort();
    out
}

/// Runs `cargo orewyn new demo_plugin <args>` in a fresh folder and returns the new crate.
fn new(tag: &str, args: &[&str]) -> PathBuf {
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join(tag);
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-orewyn"))
        .current_dir(&work)
        .env("OREWYN_TEMPLATES", checkout().join("templates"))
        .args(["orewyn", "new", "demo_plugin"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    work.join("demo_plugin")
}

/// The text of every file that came from the template.
fn sources(dir: &Path) -> String {
    let mut out = String::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let name = entry.file_name();
        if entry.file_type().unwrap().is_dir() && name != "skills" {
            out.push_str(&sources(&entry.path()));
        } else if entry.file_type().unwrap().is_file() {
            out.push_str(&fs::read_to_string(entry.path()).unwrap_or_default());
        }
    }
    out
}

/// Each `orewyn.toml` under `dir` parses.
fn manifests(dir: &Path) -> Vec<orewyn::plugin::Manifest> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        if entry.file_type().unwrap().is_dir() {
            out.extend(manifests(&entry.path()));
        } else if entry.file_name() == "orewyn.toml" {
            let text = fs::read_to_string(entry.path()).unwrap();
            let docs = orewyn::plugin::documents_from_orewyn_toml(&text).unwrap();
            out.extend(orewyn::plugin::manifests_from_section(docs.as_bytes()).unwrap());
        }
    }
    out
}

#[test]
fn each_template_is_named_for_the_crate_and_gets_the_skills() {
    for template in templates() {
        let krate = new(&format!("new-{template}"), &["--template", &template]);
        let text = sources(&krate);
        for left in ["template-name", "acme:template", "../../crates/"] {
            assert!(!text.contains(left), "{template}: {left} is left");
        }
        assert!(
            text.contains(&format!("{}/crates/orewyn-sdk", checkout().display())),
            "{template}: the SDK path points at the checkout"
        );
        let ids: Vec<String> = manifests(&krate).iter().map(|m| m.id.to_string()).collect();
        assert!(
            ids.iter().any(|id| id.starts_with("acme:demo-plugin")),
            "{template}: {ids:?}"
        );
        let rev = fs::read_to_string(krate.join("skills/.orewyn-rev")).unwrap();
        for entry in fs::read_dir(checkout().join("skills")).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !entry.path().is_dir() {
                continue;
            }
            let wanted = name != "orewyn-skills-maintain";
            for dir in [".claude/skills", ".agent/skills"] {
                let link = krate.join(dir).join(&name).join("SKILL.md");
                assert_eq!(link.exists(), wanted, "{template}: {dir}/{name}");
            }
        }
        let skill = fs::read_to_string(krate.join("skills/orewyn-game-logic/SKILL.md")).unwrap();
        assert!(!skill.contains("](../../../docs/"), "{template}");
        assert!(
            skill.contains(&format!("blob/{}/docs/", rev.trim())),
            "{template}"
        );
    }
}

#[test]
fn no_skills_leaves_the_skills_out() {
    let krate = new("new-no-skills", &["--no-skills"]);
    assert!(krate.join("orewyn.toml").exists());
    for dir in ["skills", ".claude", ".agent"] {
        assert!(!krate.join(dir).exists(), "{dir}");
    }
}

/// `cargo install` copies the binary out of the checkout that built it.
#[test]
fn an_installed_binary_finds_the_templates_without_a_setting() {
    let temp = tempfile::tempdir().unwrap();
    let installed = temp.path().join("cargo-orewyn");
    fs::copy(env!("CARGO_BIN_EXE_cargo-orewyn"), &installed).unwrap();
    let out = Command::new(&installed)
        .current_dir(temp.path())
        .env_remove("OREWYN_TEMPLATES")
        .args(["orewyn", "new", "welcome"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let krate = temp.path().join("welcome");
    let sdk = format!("{}/crates/orewyn-sdk", checkout().display());
    assert!(sources(&krate).contains(&sdk));
    assert!(krate.join("skills/.orewyn-rev").exists());
}
