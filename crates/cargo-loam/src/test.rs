//! `cargo loam test`: build the packages, then run each plugin crate's own tests.

use anyhow::Result;

use crate::{bindings, package, project, run};

/// Builds, then runs `cargo test` for each crate with the harness pointed at its package.
pub fn run(args: &[String]) -> Result<()> {
    let packages = package::run(&[])?;
    let here = std::env::current_dir()?;
    let crates = project::find(&here)?;
    for (krate, package) in crates.iter().zip(&packages) {
        let dir = package
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let mut env = vec![
            ("LOAM_PACKAGE", package.display().to_string()),
            ("LOAM_PACKAGE_DIR", dir),
        ];
        // A crate with its own WIT needs the same bindings for the host build of its tests.
        let (_, _, manifests) = package::read_manifests(krate)?;
        for (key, value) in bindings::environment(krate, &manifests)? {
            env.push((key, value));
        }
        let mut test = vec!["test", "-p", krate.name.as_str()];
        if let Some(at) = args.iter().position(|a| a == "--replay") {
            // The harness runs the recording instead of the tests.
            env.push(("LOAM_REPLAY", args.get(at + 1).cloned().unwrap_or_default()));
            test.extend(["--test", "replay"]);
        }
        run::cargo(&krate.dir, &test, &env)?;
    }
    Ok(())
}
