//! `cargo xtask check` for the SDK guides in `docs/guides/sdk/`: every guide
//! starts with the preview line, and every `rust,ignore` block quotes a file of
//! a template or of a skill's example word for word. The other Rust blocks are compiled as doctests of
//! `orewyn-sdk`, so they cannot go stale.

use std::fs;
use std::path::Path;

use anyhow::{Result, bail};

use crate::workspace_root;

const PREVIEW: &str = "Preview: this API changes before 0.7.3.";
const GUIDES: [&str; 12] = [
    "getting-started",
    "concepts",
    "events",
    "contracts",
    "data",
    "scopes",
    "reload",
    "testing",
    "limits",
    "generators",
    "skills",
    "telemetry",
];

pub fn check() -> Result<()> {
    eprintln!("check: SDK guides (preview line, quoted template code)");
    let root = workspace_root();
    let mut problems = Vec::new();
    for name in GUIDES {
        let path = root.join("docs/guides/sdk").join(format!("{name}.md"));
        let Ok(text) = fs::read_to_string(&path) else {
            problems.push(format!("{name}.md is missing"));
            continue;
        };
        if text.lines().nth(2) != Some(PREVIEW) {
            problems.push(format!("{name}.md: line 3 must be \"{PREVIEW}\""));
        }
        quoted_blocks(&root, name, &text, &mut problems);
    }
    module_examples(&root, &mut problems);
    if !problems.is_empty() {
        bail!("the SDK guides have problems:\n  {}", problems.join("\n  "));
    }
    Ok(())
}

/// A `rust,ignore` block starts with `// <path>` and the rest of it must be in that file.
fn quoted_blocks(root: &Path, name: &str, text: &str, problems: &mut Vec<String>) {
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line != "```rust,ignore" {
            continue;
        }
        let block: Vec<&str> = lines.by_ref().take_while(|l| *l != "```").collect();
        let Some(path) = block.first().and_then(|l| l.strip_prefix("// ")) else {
            problems.push(format!(
                "{name}.md: a rust,ignore block must start with `// <file of a template or example>`"
            ));
            continue;
        };
        let Ok(source) = fs::read_to_string(root.join(path.trim())) else {
            problems.push(format!("{name}.md: {path} does not exist"));
            continue;
        };
        for line in block
            .iter()
            .skip(1)
            .filter(|l| !l.trim().is_empty() && !l.contains("..."))
        {
            if !source.contains(line.trim()) {
                problems.push(format!("{name}.md: `{}` is not in {path}", line.trim()));
            }
        }
    }
}

/// Every public module of `orewyn-sdk` has a runnable example (a doc block that is not `ignore`),
/// which `cargo test --doc` compiles and runs.
fn module_examples(root: &Path, problems: &mut Vec<String>) {
    let src = root.join("crates/orewyn-sdk/src");
    let lib = fs::read_to_string(src.join("lib.rs")).unwrap_or_default();
    let hidden = ["world", "rt", "manifest"];
    for module in lib
        .lines()
        .filter_map(|l| l.strip_prefix("pub mod "))
        .filter_map(|l| l.strip_suffix(';'))
        .filter(|m| !hidden.contains(m))
    {
        let file = [
            src.join(format!("{module}.rs")),
            src.join(module).join("mod.rs"),
        ]
        .into_iter()
        .find_map(|p| fs::read_to_string(p).ok())
        .unwrap_or_default();
        let runnable = file
            .lines()
            .any(|l| matches!(l.trim(), "//! ```" | "//! ```rust" | "//! ```no_run"));
        if !runnable {
            problems.push(format!(
                "orewyn-sdk module `{module}` has no runnable doc example"
            ));
        }
    }
}
