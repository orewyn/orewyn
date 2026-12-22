//! Running the vanilla data generator.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};
use serde_json::Value;

/// Runs the data generator of `jar` with `--reports --server` into `output`.
pub fn run(java: &str, jar: &Path, output: &Path) -> Result<()> {
    eprintln!("running the data generator with {java}");
    let status = Command::new(java)
        .current_dir(jar.parent().context("jar has no directory")?)
        .arg("-DbundlerMainClass=net.minecraft.data.Main")
        .arg("-jar")
        .arg(jar)
        .args(["--reports", "--server", "--output"])
        .arg(output)
        .status()
        .with_context(|| format!("could not start {java}"))?;
    ensure!(status.success(), "the data generator failed with {status}");
    Ok(())
}

pub fn check_java(java: &str, required: u32) -> Result<()> {
    let major =
        java_major(java).with_context(|| format!("install Java {required} or pass --java"))?;
    ensure!(
        major >= required,
        "the data generator needs Java {required}, but {java} is Java {major}"
    );
    Ok(())
}

/// The major version that `java -version` reports.
pub fn java_major(java: &str) -> Result<u32> {
    let output = Command::new(java)
        .arg("-version")
        .output()
        .with_context(|| format!("could not run {java}"))?;
    let text = String::from_utf8_lossy(&output.stderr);
    text.split('"')
        .nth(1)
        .and_then(|v| v.split('.').next())
        .and_then(|v| v.parse::<u32>().ok())
        .with_context(|| format!("could not read the version of {java}: {text}"))
}

/// Reads `version.json` from the outer server jar with the `jar` tool's
/// zip reader. ponytail: shells out to the JDK instead of adding a zip
/// crate; upgrade to the `zip` crate if this task grows.
pub fn read_version_json(jar: &Path) -> Result<Value> {
    let dir = jar.with_extension("version");
    fs::create_dir_all(&dir)?;
    let status = Command::new("jar")
        .current_dir(&dir)
        .arg("xf")
        .arg(jar)
        .arg("version.json")
        .status()
        .context("could not run `jar` (part of the JDK)")?;
    ensure!(status.success(), "`jar xf` failed with {status}");
    let value = serde_json::from_slice(&fs::read(dir.join("version.json"))?)?;
    Ok(value)
}
