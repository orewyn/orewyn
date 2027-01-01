//! Running Mojang's data generator, and the Java that runs it.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// The Java program to run: `named`, else `$JAVA`, else `java`.
#[must_use]
pub fn java_command(named: Option<&str>) -> String {
    named
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned())
}

/// Runs the data generator of `jar` with `--reports --server` into `output`.
pub fn run_generator(java: &str, jar: &Path, output: &Path) -> Result<()> {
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

/// Fails unless `java` is at least version `required`.
pub fn check(java: &str, required: u32) -> Result<()> {
    let major = java_major(java)
        .with_context(|| format!("install a JDK {required} or newer, or pass --java"))?;
    ensure!(
        major >= required,
        "the data generator needs Java {required}, but {java} is Java {major}: \
         install a JDK {required} or newer, or pass --java"
    );
    Ok(())
}

/// The major version that `java -version` reports.
///
/// # Errors
///
/// `java` does not run, or prints no version.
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
