//! Building the instance binary: the `bench` profile with the `metrics` feature.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::BenchError;

/// The path of the `loam-server` binary built for benchmarks. The
/// environment variable `LOAM_SERVER_BIN` names a binary to use instead.
///
/// # Errors
///
/// Fails if the build fails.
pub fn server_binary(root: &Path) -> Result<PathBuf, BenchError> {
    if let Some(path) = std::env::var_os("LOAM_SERVER_BIN") {
        return Ok(PathBuf::from(path));
    }
    let output = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(root)
        .args([
            "build",
            "--profile",
            "bench",
            "-p",
            "loam-server",
            "--features",
            "metrics",
            "--message-format",
            "json-render-diagnostics",
        ])
        .output()?;
    if !output.status.success() {
        return Err(BenchError::Instance(format!(
            "building loam-server failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| v["reason"] == "compiler-artifact" && v["target"]["name"] == "loam-server")
        .find_map(|v| v["executable"].as_str().map(PathBuf::from))
        .ok_or_else(|| BenchError::Instance("cargo did not report the loam-server binary".into()))
}
