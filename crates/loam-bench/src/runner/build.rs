//! Building the instance binary with the `metrics` feature.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::BenchError;

/// How the instance binary is built
/// ([ADR 0285](../../../../docs/adr/0285-the-gate-measures-a-lighter-build.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    /// As shipped: for the numbers of a full run and the comparison with vanilla.
    Shipped,
    /// Without link-time optimisation: for the gate, which compares Loam with itself.
    Gate,
}

impl Build {
    /// The Cargo profile.
    const fn profile(self) -> &'static str {
        match self {
            Self::Shipped => "bench",
            Self::Gate => "gate",
        }
    }
}

/// The path of the `loam-server` binary built for benchmarks. The
/// environment variable `LOAM_SERVER_BIN` names a binary to use instead.
///
/// # Errors
///
/// Fails if the build fails.
pub fn server_binary(root: &Path, build: Build) -> Result<PathBuf, BenchError> {
    if let Some(path) = std::env::var_os("LOAM_SERVER_BIN") {
        return Ok(PathBuf::from(path));
    }
    let output = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(root)
        .args([
            "build",
            "--profile",
            build.profile(),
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
