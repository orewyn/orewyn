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
    /// The program in `crates/orewyn/java/`.
    source: &'static str,
}

impl Tool {
    pub fn find() -> Option<Self> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cache/slime-tool");
        let Ok(java) = std::fs::read_to_string(dir.join("java")) else {
            recordings::skip("no Slime tool (run `cargo xtask slime-tool --java <Java 25>`)");
            return None;
        };
        Some(Self {
            java: java.trim().to_owned(),
            classpath: std::env::join_paths(jars(&dir)).unwrap(),
            source: "SlimeTool.java",
        })
    }

    /// The tool of `AdvancedSlimePaper` 4.0, which writes Slime version 12, if it is there.
    /// It only imports.
    pub fn version_12() -> Option<Self> {
        let current = Self::find()?;
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cache/slime-tool/v12");
        if !dir.is_dir() {
            recordings::skip("no version 12 Slime tool (run `cargo xtask slime-tool` again)");
            return None;
        }
        // Its library and API come in place of the current ones.
        let others = std::env::split_paths(&current.classpath).filter(|jar| {
            let name = jar.file_name().unwrap().to_string_lossy();
            !name.starts_with("core-") && !name.starts_with("api-")
        });
        Some(Self {
            classpath: std::env::join_paths(jars(&dir).into_iter().chain(others)).unwrap(),
            source: "SlimeTool12.java",
            java: current.java,
        })
    }

    /// Runs the program in `crates/orewyn/java/`; returns what it printed.
    pub fn run(&self, command: &str, from: &Path, to: &Path) -> String {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("java")
            .join(self.source);
        let out = Command::new(&self.java)
            .arg("-cp")
            .arg(&self.classpath)
            .arg(source)
            .arg(command)
            .args([from, to])
            .output()
            .expect("java runs");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{command}: {err}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }
}

fn jars(dir: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "jar"))
        .collect()
}
