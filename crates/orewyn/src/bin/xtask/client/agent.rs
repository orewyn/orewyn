//! Compiles `crates/orewyn/java/ClientDriver.java` against the client's classes into an agent jar.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

use super::fetch::Client;

/// The `javac` or `jar` that sits beside `java`.
fn tool(java: &str, name: &str) -> PathBuf {
    Path::new(java)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from(name), |dir| dir.join(name))
}

pub fn build(java: &str, root: &Path, client: &Client, out: &Path) -> Result<PathBuf> {
    let classes = out.join("agent");
    fs::create_dir_all(&classes)?;
    let classpath = std::env::join_paths(&client.classpath)?;
    let status = Command::new(tool(java, "javac"))
        .arg("-cp")
        .arg(classpath)
        .arg("-d")
        .arg(&classes)
        .arg(root.join("crates/orewyn/java/ClientDriver.java"))
        .status()
        .context("could not run javac")?;
    ensure!(status.success(), "ClientDriver.java did not compile");
    let manifest = out.join("agent.mf");
    fs::write(&manifest, "Premain-Class: ClientDriver\n")?;
    let jar = out.join("client-driver.jar");
    let status = Command::new(tool(java, "jar"))
        .args(["--create", "--file"])
        .arg(&jar)
        .arg("--manifest")
        .arg(&manifest)
        .arg("-C")
        .arg(&classes)
        .arg(".")
        .status()
        .context("could not run jar")?;
    ensure!(status.success(), "the agent jar was not written");
    Ok(jar)
}
