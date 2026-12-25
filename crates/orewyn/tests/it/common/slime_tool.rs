//! The Slime library of `AdvancedSlimePaper` as the tests run it. It is GPL-3.0 and is not
//! committed: `cargo xtask slime-tool` fetches it. Without it a test says so and passes, except
//! in the full `cargo xtask check`.

use std::path::Path;
use std::process::Command;

use super::recordings;

/// The tool that `cargo xtask slime-tool` fetched, if it is there.
pub struct Tool {
    java: String,
    classpath: std::ffi::OsString,
}

impl Tool {
    pub fn find() -> Option<Self> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cache/slime-tool");
        let Ok(java) = std::fs::read_to_string(dir.join("java")) else {
            recordings::skip("no Slime tool (run `cargo xtask slime-tool --java <Java 25>`)");
            return None;
        };
        let jars = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "jar"));
        Some(Self {
            java: java.trim().to_owned(),
            classpath: std::env::join_paths(jars).unwrap(),
        })
    }

    /// Runs `crates/orewyn/java/SlimeTool.java`; returns what it printed.
    pub fn run(&self, command: &str, from: &Path, to: &Path) -> String {
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/java/SlimeTool.java");
        let out = Command::new(&self.java)
            .arg("-cp")
            .arg(&self.classpath)
            .args([source, command])
            .args([from, to])
            .output()
            .expect("java runs");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{command}: {err}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }
}
