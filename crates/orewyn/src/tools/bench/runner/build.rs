//! Building the instance binary with the `metrics` feature.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::bench::error::BenchError;

/// How the instance binary is built
/// ([ADR-0191](../../../../docs/adr/ADR-0191-the-gate-measures-a-lighter-build.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    /// As shipped: for the numbers of a full run and the comparison with vanilla.
    Shipped,
    /// Without link-time optimisation: for the gate, which compares orewyn with itself.
    Gate,
    /// As shipped, without the counting allocator: its shared counters make threads that
    /// allocate wait for each other, which hides what more cores give. For a speedup.
    Uncounted,
}

impl Build {
    /// The Cargo profile.
    const fn profile(self) -> &'static str {
        match self {
            Self::Shipped | Self::Uncounted => "bench",
            Self::Gate => "gate",
        }
    }
}

/// The path of the `orewyn` binary built for benchmarks. The
/// environment variable `OREWYN_SERVER_BIN` names a binary to use instead.
///
/// # Errors
///
/// Fails if the build fails.
pub fn server_binary(root: &Path, build: Build) -> Result<PathBuf, BenchError> {
    if let Some(path) = std::env::var_os("OREWYN_SERVER_BIN") {
        return Ok(PathBuf::from(path));
    }
    let output = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(root)
        .args([
            "build",
            "--profile",
            build.profile(),
            "-p",
            "orewyn",
            "--message-format",
            "json-render-diagnostics",
        ])
        .args(match build {
            Build::Uncounted => &[][..],
            Build::Shipped | Build::Gate => &["--features", "metrics"][..],
        })
        .output()?;
    if !output.status.success() {
        return Err(BenchError::Instance(format!(
            "building orewyn failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| v["reason"] == "compiler-artifact" && v["target"]["name"] == "orewyn")
        .find_map(|v| v["executable"].as_str().map(PathBuf::from))
        .ok_or_else(|| BenchError::Instance("cargo did not report the orewyn binary".into()))
}
