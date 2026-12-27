//! The game build: `orewyn` without the `java` feature compiles with no Java
//! protocol code in it ([ADR-0385](../../../docs/adr/ADR-0385-game-build.md)).

use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, ensure};

/// What `java` adds. None of it may be compiled into a game build.
const JAVA_ONLY: [&str; 1] = ["src/instance/java/"];

/// The crates that only `java` adds.
const JAVA_CRATES: [&str; 2] = ["orewyn_edge", "orewyn_protocol"];

/// Lints the game build, then reads which source files the compiler read for it.
pub(super) fn check(root: &Path) -> Result<()> {
    eprintln!("check: game build");
    let output = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["clippy", "--package", "orewyn", "--no-default-features"])
        .args(["--features", "instance", "--lib", "--bin", "orewyn"])
        .args(["--target-dir", "target/game"])
        .args(["--message-format", "json-render-diagnostics"])
        .args(["--", "-D", "warnings"])
        .stderr(Stdio::inherit())
        .output()
        .context("running the game build")?;
    ensure!(output.status.success(), "check failed: game build");
    let messages = String::from_utf8(output.stdout).context("cargo wrote no UTF-8")?;
    let crates = java_crates(&messages);
    ensure!(
        crates.is_empty(),
        "check failed: the game build compiles {crates:?}, take it behind the `java` feature"
    );
    let dep_info = dep_info(&messages).context("cargo named no library of the game build")?;
    let sources =
        std::fs::read_to_string(&dep_info).with_context(|| format!("reading {dep_info}"))?;
    let found = java_sources(&sources)?;
    ensure!(
        found.is_empty(),
        "check failed: the game build compiles Java protocol code, put it behind the `java` \
         feature: {found:?}"
    );
    Ok(())
}

/// The crates of `JAVA_CRATES` that the build compiled.
fn java_crates(messages: &str) -> Vec<&'static str> {
    let built: Vec<_> = messages
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|m| m["reason"] == "compiler-artifact")
        .collect();
    JAVA_CRATES
        .into_iter()
        .filter(|name| built.iter().any(|m| m["target"]["name"] == *name))
        .collect()
}

/// The dep-info file of the `orewyn` library, which lies next to its metadata:
/// `liborewyn-<hash>.rmeta` and `orewyn-<hash>.d`.
fn dep_info(messages: &str) -> Option<String> {
    messages
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|m| m["reason"] == "compiler-artifact" && m["target"]["name"] == "orewyn")
        // The binary has the same name, and its dep-info names only its own files.
        .filter(|m| m["target"]["kind"][0] == "lib")
        .filter_map(|m| {
            let file = m["filenames"].as_array()?.iter().find_map(|f| {
                let path = Path::new(f.as_str()?);
                let hash = path.file_name()?.to_str()?.strip_prefix("liborewyn-")?;
                let stem = hash.strip_suffix(".rmeta")?;
                Some(path.with_file_name(format!("orewyn-{stem}.d")))
            })?;
            Some(file.to_string_lossy().into_owned())
        })
        .next_back()
}

/// The files of `JAVA_ONLY` that a dep-info file names.
fn java_sources(dep_info: &str) -> Result<Vec<&str>> {
    ensure!(
        dep_info.contains("src/lib.rs"),
        "the dep-info of the game build does not name its sources"
    );
    let mut found: Vec<&str> = dep_info
        .split_whitespace()
        .map(|f| f.trim_end_matches(':'))
        .filter(|f| {
            JAVA_ONLY
                .iter()
                .any(|dir| f.replace('\\', "/").contains(dir))
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::{dep_info, java_crates, java_sources};

    #[test]
    fn a_java_source_in_the_dep_info_is_reported_once() {
        let file = "a.d: crates/orewyn/src/lib.rs crates/orewyn/src/instance/java/io.rs\n\
                    crates/orewyn/src/instance/java/io.rs:\n";
        assert_eq!(
            java_sources(file).unwrap(),
            ["crates/orewyn/src/instance/java/io.rs"]
        );
        assert!(
            java_sources("a.d: crates/orewyn/src/lib.rs")
                .unwrap()
                .is_empty()
        );
        assert!(java_sources("").is_err());
    }

    #[test]
    fn a_java_crate_of_the_game_build_is_reported() {
        let message = r#"{"reason":"compiler-artifact","target":{"name":"orewyn_protocol"}}"#;
        assert_eq!(java_crates(message), ["orewyn_protocol"]);
        assert!(java_crates("{}").is_empty());
    }

    #[test]
    fn the_dep_info_lies_next_to_the_metadata() {
        let message = r#"{"reason":"compiler-artifact","target":{"name":"orewyn","kind":["lib"]},"filenames":["/t/deps/liborewyn-1a.rmeta"]}"#;
        assert_eq!(dep_info(message).unwrap(), "/t/deps/orewyn-1a.d");
        assert_eq!(dep_info("{}"), None);
    }
}
