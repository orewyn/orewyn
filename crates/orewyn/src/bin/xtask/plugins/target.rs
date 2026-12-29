//! The check that the plugin target is installed.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

pub(super) const TARGET: &str = "wasm32-wasip2";

/// Fails early, with the fix, when the rust-std of the plugin target is missing.
pub(super) fn ensure_target() -> Result<()> {
    let out = Command::new("rustc")
        .args(["--print", "target-libdir", "--target", TARGET])
        .output()
        .context("running rustc")?;
    let libdir = String::from_utf8_lossy(&out.stdout);
    ensure!(
        target_installed(Path::new(libdir.trim())),
        "{}",
        missing_target_message(rustup_available())
    );
    Ok(())
}

/// True when the libdir of the target holds a standard library.
fn target_installed(libdir: &Path) -> bool {
    fs::read_dir(libdir).is_ok_and(|mut d| {
        d.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("libcore")))
    })
}

fn rustup_available() -> bool {
    Command::new("rustup")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn missing_target_message(rustup: bool) -> String {
    if rustup {
        format!(
            "the {TARGET} target is not installed; run `rustup target add {TARGET}` and try again"
        )
    } else {
        format!(
            "the {TARGET} target is not installed and rustup was not found; Orewyn needs rustup \
             (a Rust from a package manager such as Homebrew cannot add targets). Install it from \
             https://rustup.rs or with `brew install rustup`, then run `rustup target add {TARGET}`"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_libdir_is_not_installed() {
        assert!(!target_installed(Path::new("/nonexistent/orewyn/libdir")));
    }

    #[test]
    fn libdir_with_libcore_is_installed() {
        let dir = std::env::temp_dir().join(format!("orewyn-libdir-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap_or_default();
        fs::write(dir.join("libcore-abc.rlib"), b"").unwrap_or_default();
        assert!(target_installed(&dir));
        fs::remove_dir_all(&dir).unwrap_or_default();
    }

    #[test]
    fn message_names_the_fix() {
        assert!(missing_target_message(true).contains("rustup target add wasm32-wasip2"));
    }

    #[test]
    fn message_without_rustup_says_to_install_it() {
        let m = missing_target_message(false);
        assert!(m.contains("https://rustup.rs") && m.contains("brew install rustup"));
    }
}
