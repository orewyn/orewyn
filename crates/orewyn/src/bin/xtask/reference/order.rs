//! Vanilla's decoration order: the Java agent `crates/orewyn/java/DecorationOrderAgent.java` writes one
//! line for each decorated chunk while the server runs, and this module builds the agent and reads
//! the lines ([ADR-0564](../../../docs/adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::workspace_root;

const AGENT: &str = "DecorationOrderAgent";

/// The file in a server folder that the agent writes, and the recording keeps next to its
/// manifest.
pub const ORDER_FILE: &str = "order.txt";

/// Compiles the agent into `dir` and packs it into a jar on the boot class path, where the
/// server's class loader finds it. `java` picks the JDK whose `javac` and `jar` are used.
pub fn build_agent(java: &str, dir: &Path) -> Result<PathBuf> {
    let tool = |name: &str| match Path::new(java).parent() {
        Some(bin) if !bin.as_os_str().is_empty() => bin.join(name),
        _ => PathBuf::from(name),
    };
    let classes = dir.join("classes");
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    fs::create_dir_all(&classes)?;
    let jar = format!("{AGENT}.jar");
    let manifest = dir.join("MANIFEST.MF");
    fs::write(
        &manifest,
        format!("Premain-Class: {AGENT}\nBoot-Class-Path: {jar}\n"),
    )?;
    let source = workspace_root().join(format!("crates/orewyn/java/{AGENT}.java"));
    run(Command::new(tool("javac"))
        .arg("-d")
        .arg(&classes)
        .arg(source))?;
    let jar = dir.join(jar);
    run(Command::new(tool("jar"))
        .arg("--create")
        .arg("--file")
        .arg(&jar)
        .arg("--manifest")
        .arg(&manifest)
        .arg("-C")
        .arg(&classes)
        .arg("."))?;
    Ok(jar)
}

fn run(command: &mut Command) -> Result<()> {
    let program = command.get_program().to_owned();
    let status = command
        .status()
        .with_context(|| format!("could not start {}", program.display()))?;
    ensure!(status.success(), "{} failed", program.display());
    Ok(())
}

/// The chunks of `dimension` in the order in which the server decorated them.
///
/// # Errors
/// When two decorations overlapped or a chunk was decorated twice (the order is then not total),
/// or the agent recorded nothing.
pub fn read(file: &Path, dimension: &str) -> Result<Vec<(i32, i32)>> {
    let text = fs::read_to_string(file)
        .with_context(|| format!("the agent wrote no {}", file.display()))?;
    parse(&text, dimension)
}

fn parse(text: &str, dimension: &str) -> Result<Vec<(i32, i32)>> {
    let mut order = Vec::new();
    let mut seen = BTreeSet::new();
    for line in text.lines() {
        if line == "overlap" {
            bail!("two chunks were decorated at once: vanilla's order is not total");
        }
        let mut words = line.split(' ');
        let (Some(name), Some(x), Some(z), None) =
            (words.next(), words.next(), words.next(), words.next())
        else {
            bail!("unexpected line in the decoration order: {line:?}");
        };
        if name != dimension {
            continue;
        }
        let pos = (x.parse()?, z.parse()?);
        ensure!(seen.insert(pos), "chunk {pos:?} was decorated twice");
        order.push(pos);
    }
    ensure!(
        !order.is_empty(),
        "no decoration of {dimension} was recorded: see the server's log for the agent's error"
    );
    Ok(order)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;

    #[test]
    fn the_order_of_one_dimension_is_kept_and_a_partial_order_is_refused() {
        let text = "minecraft:overworld 1 -2\nminecraft:the_end 0 0\nminecraft:overworld -3 4\n";
        assert_eq!(
            parse(text, "minecraft:overworld").unwrap(),
            [(1, -2), (-3, 4)]
        );
        assert!(parse(text, "minecraft:the_nether").is_err());
        let twice = "a 0 0\na 0 0\n";
        assert!(parse(twice, "a").is_err());
        assert!(parse("a 0 0\noverlap\na 1 0\n", "a").is_err());
    }
}
